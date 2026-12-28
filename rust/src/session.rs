use crate::render::Index;
use crate::search::Query;

use glocal_states::{Buffer, Tabs};
use my_ui::Border;

use tokio::sync::{Mutex, RwLock};

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub(super) struct State {
    pub(super) config: RwLock<Config>,
    pub(super) sessions: Sessions,
}

#[derive(Default)]
pub(super) struct Config {
    pub(super) border: Border,
    pub(super) context: usize,
    pub(super) prompt: bool,
}

impl Config {
    pub(super) fn configure(&mut self, context: i64, prompt: bool) {
        self.context = match context {
            1..=10 => context as usize,
            _ => 2,
        };
        self.prompt = prompt;
    }
}

pub(super) type Sessions = Arc<Mutex<Tabs<Session>>>;

pub(super) struct Session {
    pub(super) buf: Buffer,
    pub(super) view: View,
}

pub(super) enum View {
    Searching(Running),
    Ready(Index),
}

pub(super) struct Search {
    pub(super) query: Query,
    pub(super) width: usize,
    pub(super) cancelled: AtomicBool,
}

// Only the session owns this guard. Hiding the window keeps the session alive.
pub(super) struct Running(pub(super) Arc<Search>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.cancelled.store(true, Ordering::Relaxed);
    }
}
