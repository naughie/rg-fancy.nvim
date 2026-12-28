use crate::render::{self, Index};
use crate::search::{self, Query, Results};
use crate::session::{Running, Search, Sessions, View};

use my_ui::{self as ui, Client, Panel, Result, Ui};
use nvim_router::prelude::{Array, FromParams as _, api};

use tokio::task;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

async fn prepare(
    nvim: &Client,
    input: Panel,
    results: Panel,
    context: usize,
) -> Result<(Query, usize)> {
    let args: Array = nvim
        .request::<api::NvimExecLua, _>((
            r#"
local api, buf, win = vim.api, ...
local fields = api.nvim_buf_get_lines(buf, 0, 3, false)
api.nvim_win_set_cursor(win, { 1, 0 })
return {
    vim.fn.getcwd(),
    api.nvim_win_get_width(win),
    fields,
}
"#,
            (input.buf.id(), results.win.id()),
        ))
        .await?;
    let (cwd, width, fields) = <(String, usize, Array)>::from_params(args)?;
    let (path, pattern, globs) = <(String, String, String)>::from_params(fields)?;

    let query = Query {
        cwd: cwd.into(),
        path,
        pattern,
        globs,
        context,
    };
    Ok((query, width))
}

pub(super) async fn start(nvim: &Client, ui: Ui, sessions: &Sessions, context: usize) -> Result {
    // Keep the previous worker from publishing while its replacement is prepared.
    let mut tabs = sessions.lock().await;
    let Some(panel) = ui.panel(false).await else {
        return Ok(());
    };
    let Some(input) = ui.panel(true).await else {
        return Ok(());
    };
    let Some(session) = tabs.get_mut(ui.tab).filter(|s| s.buf == panel.buf) else {
        return Ok(());
    };
    let (query, width) = prepare(nvim, input, panel, context).await?;

    ui.close(nvim, true).await?;
    render::searching(&query)
        .draw_buffer(nvim, panel.buf, false)
        .await?;

    let search = Arc::new(Search {
        query,
        width,
        cancelled: AtomicBool::new(false),
    });
    session.view = View::Searching(Running(Arc::clone(&search)));
    drop(tabs);

    let sessions = Arc::clone(sessions);
    let nvim = nvim.clone();
    let worker = task::spawn_blocking({
        let search = Arc::clone(&search);
        move || search::run(&search.query, &search.cancelled)
    });

    task::spawn(async move {
        let results = worker.await.unwrap_or_else(|e| Results {
            errors: vec![(None, e.to_string())],
            ..Results::default()
        });
        let result = publish(&nvim, &sessions, ui, search, results).await;
        ui::report(&nvim, "rg-fancy::grep", result).await;
    });
    Ok(())
}

async fn publish(
    nvim: &Client,
    sessions: &Sessions,
    ui: Ui,
    search: Arc<Search>,
    results: Results,
) -> Result {
    if search.cancelled.load(Ordering::Relaxed) {
        return Ok(());
    }
    let Results {
        paths,
        files,
        errors,
    } = results;
    let (mut doc, mut index) = render::results(&search.query, paths, &files, errors, search.width);
    index.initialize(&mut doc);

    // A replacement search or buffer wipe can cancel the worker during rendering.
    let mut tabs = sessions.lock().await;
    let Some(session) = tabs.get_mut(ui.tab) else {
        return Ok(());
    };
    if !matches!(&session.view, View::Searching(active) if Arc::ptr_eq(&active.0, &search)) {
        return Ok(());
    }

    doc.draw_buffer(nvim, session.buf, false).await?;
    let result = match ui.panel(false).await {
        Some(panel) if panel.buf == session.buf => select_first(nvim, panel, &mut index).await,
        _ => Ok(()),
    };
    session.view = View::Ready(index);
    result
}

// Results can arrive while the buffer is hidden. Place the cursor once it has a window.
pub(super) async fn select_first(nvim: &Client, panel: Panel, index: &mut Index) -> Result {
    let Some(row) = index.initial_target() else {
        return Ok(());
    };

    let placed: bool = nvim
        .request::<api::NvimExecLua, _>((
            r#"
local api, win, buf, row = vim.api, ...
if not api.nvim_win_is_valid(win) or api.nvim_win_get_buf(win) ~= buf then return false end
api.nvim_win_set_cursor(win, { row, 0 })
return true
"#,
            (panel.win.id(), panel.buf.id(), row),
        ))
        .await?;
    if placed {
        index.selected = Some(0);
    }
    Ok(())
}
