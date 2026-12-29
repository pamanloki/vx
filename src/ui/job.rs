//! A command running in its own pseudo-terminal, shown inside a panel.
//!
//! `script` from util-linux provides the terminal. Keys go straight to it, so
//! sudo and xbps ask their questions as usual and no password is kept here.

use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

/// Just enough of a terminal for progress bars: \r, \n, erase line.
#[derive(Default)]
pub(super) struct Screen {
    pub(super) lines: Vec<String>,
    line: Vec<char>,
    column: usize,
    /// bytes of a sequence or character still incomplete
    pending: Vec<u8>,
}

impl Screen {
    pub(super) fn feed(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
        let data = std::mem::take(&mut self.pending);
        let ready = match std::str::from_utf8(&data) {
            Ok(_) => data.len(),
            // keep a character that was cut in half for the next round
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => data.len(),
        };
        let text = String::from_utf8_lossy(&data[..ready]).into_owned();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            match c {
                '\n' => {
                    self.lines.push(self.line.iter().collect());
                    self.line.clear();
                    self.column = 0;
                }
                '\r' => self.column = 0,
                '\x08' => self.column = self.column.saturating_sub(1),
                '\x1b' => {
                    if chars.next() == Some('[') {
                        for end in chars.by_ref() {
                            if ('\x40'..='\x7e').contains(&end) {
                                if end == 'K' {
                                    self.line.truncate(self.column);
                                }
                                break;
                            }
                        }
                    }
                }
                '\t' => self.put(' '),
                c if c.is_control() => {}
                c => self.put(c),
            }
        }
        self.pending = data[ready..].to_vec();
    }

    fn put(&mut self, c: char) {
        if self.column < self.line.len() {
            self.line[self.column] = c;
        } else {
            self.line.push(c);
        }
        self.column += 1;
    }

    /// The finished lines and the one being written.
    pub(super) fn all(&self) -> impl Iterator<Item = String> + '_ {
        self.lines
            .iter()
            .cloned()
            .chain(std::iter::once(self.line.iter().collect()))
    }
}

pub(super) struct Job {
    pub(super) title: String,
    pub(super) screen: Screen,
    /// None while running
    pub(super) ok: Option<bool>,
    /// lines scrolled up from the bottom
    pub(super) back: usize,
    child: Child,
    input: Option<ChildStdin>,
    output: Receiver<Vec<u8>>,
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

impl Job {
    pub(super) fn start(
        title: String,
        command: &Command,
        columns: u16,
        rows: u16,
    ) -> io::Result<Job> {
        let words: Vec<String> = std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|w| quote(&w.to_string_lossy()))
            .collect();
        let line = format!(
            "stty cols {columns} rows {rows} 2>/dev/null; exec {}",
            words.join(" ")
        );
        let mut child = Command::new("script")
            .args(["-qfec", &line, "/dev/null"])
            // script uses $SHELL, which may not speak sh
            .env("SHELL", "/bin/sh")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let (tx, output) = mpsc::channel();
        let mut streams: Vec<Box<dyn Read + Send>> = Vec::new();
        streams.extend(
            child
                .stdout
                .take()
                .map(|s| Box::new(s) as Box<dyn Read + Send>),
        );
        streams.extend(
            child
                .stderr
                .take()
                .map(|s| Box::new(s) as Box<dyn Read + Send>),
        );
        for mut stream in streams {
            let tx = tx.clone();
            thread::spawn(move || {
                let mut chunk = [0; 4096];
                while let Ok(n) = stream.read(&mut chunk) {
                    if n == 0 || tx.send(chunk[..n].to_vec()).is_err() {
                        break;
                    }
                }
            });
        }
        let input = child.stdin.take();
        Ok(Job {
            title,
            screen: Screen::default(),
            ok: None,
            back: 0,
            child,
            input,
            output,
        })
    }

    /// Collect output. True once, when the command has just finished.
    pub(super) fn poll(&mut self) -> bool {
        while let Ok(chunk) = self.output.try_recv() {
            self.screen.feed(&chunk);
        }
        if self.ok.is_some() {
            return false;
        }
        let Ok(Some(status)) = self.child.try_wait() else {
            return false;
        };
        // the readers may still be holding the last lines
        while let Ok(chunk) = self
            .output
            .recv_timeout(std::time::Duration::from_millis(100))
        {
            self.screen.feed(&chunk);
        }
        self.ok = Some(status.success());
        self.input = None;
        true
    }

    pub(super) fn send(&mut self, bytes: &[u8]) {
        if let Some(input) = &mut self.input {
            // a finished command simply takes no more keys
            let _ = input.write_all(bytes).and_then(|()| input.flush());
        }
        self.back = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen() {
        let mut s = Screen::default();
        s.feed(b"10%\r 55%\r100%\nold\r\x1b[Knew \xe2\x9c");
        s.feed(b"\x93");
        assert_eq!(s.all().collect::<Vec<_>>(), ["100%", "new ✓"]);
        assert_eq!(quote("a'b"), r"'a'\''b'");
    }
}
