use crate::grep;
use crate::render::{self, Index, Movement};
use crate::session::{Config, Session, Sessions, State, View};

use glocal_states::{Buffer, Tabpage};
use my_ui::{self as ui, Border, Client, Options, Result, Screen, Size, Ui};
use nvim_router::prelude::{Object, api};

use tokio::sync::RwLock;

pub(super) enum Event {
    Border(Border),
    Configure { context: i64, prompt: bool },
    Wipeout(Buffer),
    Tabs(Vec<Tabpage>),
    Tab(Tabpage, Command),
}

pub(super) enum Command {
    Open(Open),
    CloseResults,
    CloseInput,
    FocusInput,
    FocusResults,
    ClearInput,
    NextField,
    Grep,
    OpenItem,
    Navigate(Movement),
}

pub(super) async fn apply(state: &State, nvim: &Client, event: Event) -> Result {
    let sessions = &state.sessions;
    match event {
        Event::Border(border) => state.config.write().await.border = border,
        Event::Configure { context, prompt } => {
            state.config.write().await.configure(context, prompt)
        }
        Event::Wipeout(buf) => sessions
            .lock()
            .await
            .retain(|_, session| session.buf != buf),
        Event::Tabs(live) => retain_live(nvim, sessions, &live).await?,
        Event::Tab(tab, command) => {
            let ui = Ui {
                plugin: "rg-fancy",
                tab,
            };
            match command {
                Command::Open(mode) => open(nvim, ui, sessions, &state.config, mode).await?,
                Command::CloseResults => ui.close(nvim, false).await?,
                Command::CloseInput => ui.close(nvim, true).await?,
                Command::FocusInput => ui.focus(nvim, true).await?,
                Command::FocusResults => ui.focus(nvim, false).await?,
                Command::ClearInput => clear_input(nvim, ui).await?,
                Command::NextField => next_field(nvim, ui).await?,
                Command::Grep => {
                    let context = state.config.read().await.context;
                    grep::start(nvim, ui, sessions, context).await?;
                }
                Command::OpenItem => open_item(nvim, ui, sessions).await?,
                Command::Navigate(movement) => navigate(nvim, ui, sessions, movement).await?,
            }
        }
    }
    Ok(())
}

#[derive(PartialEq)]
pub(super) enum Open {
    Results,
    Input,
    Insert,
}

async fn open(
    nvim: &Client,
    ui: Ui,
    sessions: &Sessions,
    config: &RwLock<Config>,
    mode: Open,
) -> Result {
    let mut sessions = sessions.lock().await;
    let screen = Screen::read(nvim).await?;
    let config = config.read().await;
    let layout = screen.layout(
        &config.border,
        screen.main(),
        Size::new(screen.columns / 4, 4),
        true,
    );
    if mode == Open::Results || ui.panel(false).await.is_none() {
        let opts = Options {
            persist: true,
            reuse: sessions.get(ui.tab).map(|session| session.buf),
            hide_cursor: true,
            ..Default::default()
        };
        let main = ui
            .show(nvim, "results", &config.border, layout.main, opts)
            .await?;
        let empty = match sessions.get_mut(ui.tab).filter(|s| s.buf == main.buf) {
            Some(session) => match &mut session.view {
                View::Searching(_) => false,
                View::Ready(index) => {
                    grep::select_first(nvim, main, index).await?;
                    index.is_empty()
                }
            },
            None => {
                render::initial().draw(nvim, main, false).await?;
                sessions.set(
                    ui.tab,
                    Session {
                        buf: main.buf,
                        view: View::Ready(Index::default()),
                    },
                );
                true
            }
        };
        nvim.request::<api::NvimExecLua, Object>((
            r#"
local api, win = vim.api, ...
local ns = api.nvim_create_namespace("NaughieRgFancy")
local matched = api.nvim_get_hl(0, { name = "RgFancyMatched", link = false })
api.nvim_win_set_hl_ns(win, ns)
api.nvim_set_hl(ns, "RgFancyMatchedTick", { fg = matched.bg or 0 })
"#,
            (main.win.id(),),
        ))
        .await?;

        if mode == Open::Results && (!config.prompt || !empty) {
            return Ok(());
        }
    }
    let input = if let Some(input) = ui.panel(true).await {
        ui.focus(nvim, true).await?;
        input
    } else {
        let opts = Options {
            companion: true,
            ..Default::default()
        };
        let input = ui
            .show(nvim, "input", &config.border, layout.companion, opts)
            .await?;
        render::input().draw(nvim, input, true).await?;
        input
    };
    drop(config);

    if mode != Open::Input {
        ui::command(nvim, input.win, "startinsert!").await?;
    }
    Ok(())
}

async fn navigate(nvim: &Client, ui: Ui, sessions: &Sessions, movement: Movement) -> Result {
    let mut sessions = sessions.lock().await;
    let Some(Session {
        view: View::Ready(index),
        ..
    }) = sessions.get_mut(ui.tab)
    else {
        return Ok(());
    };
    let Some(panel) = ui.panel(false).await else {
        return Ok(());
    };

    let row = ui::cursor(nvim, panel.win).await?;
    let Some(next) = index.movement(movement, row) else {
        return Ok(());
    };

    next.doc.update(nvim, panel).await?;
    ui::move_to(nvim, panel.win, next.target, 0).await?;
    index.selected = Some(next.index);
    Ok(())
}

async fn open_item(nvim: &Client, ui: Ui, sessions: &Sessions) -> Result {
    let sessions = sessions.lock().await;
    let Some(Session {
        view: View::Ready(index),
        ..
    }) = sessions.get(ui.tab)
    else {
        return Ok(());
    };
    let Some(panel) = ui.panel(false).await else {
        return Ok(());
    };

    let row = ui::cursor(nvim, panel.win).await?;
    if let Some((path, row)) = index.location(row) {
        ui::open_file(nvim, ui.tab, path, false, row).await?;
    }
    Ok(())
}

async fn retain_live(nvim: &Client, sessions: &Sessions, live: &[Tabpage]) -> Result {
    let mut sessions = sessions.lock().await;
    for (_, session) in sessions.retain_live(live) {
        ui::delete_buffer(nvim, session.buf).await?;
    }
    Ok(())
}

async fn clear_input(nvim: &Client, ui: Ui) -> Result {
    if let Some(input) = ui.panel(true).await {
        render::input().draw(nvim, input, true).await?;
        ui::move_to(nvim, input.win, 1, 0).await?;
    }
    Ok(())
}

async fn next_field(nvim: &Client, ui: Ui) -> Result {
    if let Some(input) = ui.panel(true).await {
        let row = ui::cursor(nvim, input.win).await? % 3;
        let lines = ui::lines(nvim, input.buf).await?;
        if let Some(line) = lines.get(row) {
            ui::move_to(nvim, input.win, row.saturating_add(1), line.len()).await?;
        }
    }
    Ok(())
}
