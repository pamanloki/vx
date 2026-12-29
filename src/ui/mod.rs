//! Interactive package browser.

mod clean;
mod draw;
mod job;
mod state;

use std::io;
use std::time::Duration;

use ratatui::crossterm::event::{self, Event, KeyEventKind};

use state::Browser;

pub fn run() -> io::Result<()> {
    let mut app = Browser::new();
    let mut term = ratatui::init();
    let result = (|| {
        loop {
            app.receive();
            term.draw(|f| app.draw(f))?;
            if event::poll(Duration::from_millis(50))?
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
                && !app.key(key, &mut term)?
            {
                return Ok(());
            }
        }
    })();
    ratatui::restore();
    result
}
