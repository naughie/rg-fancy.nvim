use crate::actions::{self, Command, Event, Open};
use crate::render::Movement;
use crate::session::State;

use glocal_states::{Buffer, Tabpage};
use my_ui::{Border, Client, Error, Result, report};
use nvim_router::prelude::{Array, FromParams as _, NeovimHandler, Nil};

use tokio::io::Stdout;

#[derive(Default)]
pub struct Handler {
    state: State,
}

impl NeovimHandler<Stdout> for Handler {
    type Response = std::result::Result<Nil, &'static str>;

    async fn handle_request(&self, _: &str, _: Array, _: Client) -> Self::Response {
        Err("Unknown request")
    }

    async fn handle_notify(&self, name: &str, args: Array, nvim: Client) {
        let result = match decode(name, args) {
            Ok(event) => actions::apply(&self.state, &nvim, event).await,
            Err(e) => Err(e),
        };
        if result.is_err() {
            report(&nvim, &format!("rg-fancy::{name}"), result).await;
        }
    }
}

fn decode(name: &str, args: Array) -> Result<Event> {
    let command = match name {
        "border" => {
            let (border,) = <(Array,)>::from_params(args)?;
            return Ok(Event::Border(Border::decode(border)?));
        }
        "configure" => {
            let (context, prompt) = <(i64, bool)>::from_params(args)?;
            return Ok(Event::Configure { context, prompt });
        }
        "wipeout" => return Ok(Event::Wipeout(<(Buffer,)>::from_params(args)?.0)),
        "tabs" => return Ok(Event::Tabs(<(Vec<Tabpage>,)>::from_params(args)?.0)),
        "open_results" => Command::Open(Open::Results),
        "open_input" => Command::Open(Open::Input),
        "open_and_ins_input" => Command::Open(Open::Insert),
        "close_results" => Command::CloseResults,
        "close_input" => Command::CloseInput,
        "focus_input" => Command::FocusInput,
        "focus_results" => Command::FocusResults,
        "clear_input" => Command::ClearInput,
        "next_field" => Command::NextField,
        "grep" => Command::Grep,
        "open_item_current" => Command::OpenItem,
        "goto_next_item_line" => Command::Navigate(Movement::Next),
        "goto_prev_item_line" => Command::Navigate(Movement::Previous),
        "goto_first_item_line" => Command::Navigate(Movement::First),
        "goto_last_item_line" => Command::Navigate(Movement::Last),
        _ => return Err(Error::Invalid("Unknown search action")),
    };

    let (tab,) = <(Tabpage,)>::from_params(args)?;
    Ok(Event::Tab(tab, command))
}
