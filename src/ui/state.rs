//! Browser state: filtering, selection, keys and package actions.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::io;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;

use crate::exec;
use crate::query::{self, Entry};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum View {
    All,
    Installed,
    Updates,
}

pub(super) const VIEWS: [(View, &str); 3] = [
    (View::Installed, "Installed"),
    (View::All, "All"),
    (View::Updates, "Updates"),
];

pub(super) enum Loaded {
    All(Vec<Entry>),
    Updates(HashMap<String, String>),
    Info(String, Vec<(String, Vec<String>)>),
}

pub(super) enum Action {
    Install,
    Remove,
    Upgrade,
}

pub(super) struct Browser {
    pub(super) all: Vec<Entry>,
    pub(super) updates: HashMap<String, String>,
    pub(super) shown: Vec<usize>,
    pub(super) list: ListState,
    pub(super) offset: usize,
    pub(super) matcher: Matcher,
    pub(super) view: View,
    pub(super) query: String,
    pub(super) typing: bool,
    pub(super) marked: BTreeSet<String>,
    pub(super) info: HashMap<String, Vec<(String, Vec<String>)>>,
    pub(super) asked: String,
    pub(super) scroll: u16,
    pub(super) loading: bool,
    pub(super) tx: Sender<Loaded>,
    pub(super) rx: Receiver<Loaded>,
}

impl Browser {
    pub(super) fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = Browser {
            all: query::installed(),
            updates: HashMap::new(),
            shown: Vec::new(),
            list: ListState::default(),
            offset: 0,
            matcher: Matcher::new(Config::DEFAULT),
            view: View::Installed,
            query: String::new(),
            typing: true,
            marked: BTreeSet::new(),
            info: HashMap::new(),
            asked: String::new(),
            scroll: 0,
            loading: true,
            tx,
            rx,
        };
        app.refilter();
        app.load();
        app
    }

    /// Repository index and updates are slow, so fetch them off the UI thread.
    pub(super) fn load(&self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(Loaded::All(query::search("")));
        });
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(Loaded::Updates(query::updates()));
        });
    }

    pub(super) fn current(&self) -> Option<&Entry> {
        self.list
            .selected()
            .and_then(|i| self.shown.get(i))
            .map(|&i| &self.all[i])
    }

    pub(super) fn refilter(&mut self) {
        let keep = self.current().map(|p| p.name.clone());
        let q = self.query.to_lowercase();
        let pattern = pattern(&q);
        let mut buf = Vec::new();
        let mut hits = Vec::new();
        for (i, p) in self.all.iter().enumerate() {
            let visible = match self.view {
                View::All => true,
                // a search from here covers every package
                View::Installed => p.installed || !q.is_empty(),
                View::Updates => self.updates.contains_key(&p.name),
            };
            if !visible {
                continue;
            }
            if q.is_empty() {
                hits.push((0, Reverse(0), 0, i));
                continue;
            }
            // exact, prefix, fuzzy name, then description
            let score = pattern.score(Utf32Str::new(&p.name, &mut buf), &mut self.matcher);
            let name = p.name.to_lowercase();
            let tier = match score {
                _ if name == q => 0,
                _ if name.starts_with(&q) => 1,
                Some(_) => 2,
                None if p.desc.to_lowercase().contains(&q) => 3,
                None => continue,
            };
            hits.push((tier, Reverse(score.unwrap_or(0)), name.len(), i));
        }
        hits.sort_unstable();
        self.shown = hits.into_iter().map(|h| h.3).collect();
        let at = keep
            .and_then(|n| self.shown.iter().position(|&i| self.all[i].name == n))
            .unwrap_or(0);
        self.list = ListState::default();
        self.list.select((!self.shown.is_empty()).then_some(at));
    }

    pub(super) fn step(&mut self, by: isize) {
        if self.shown.is_empty() {
            return;
        }
        let at = self.list.selected().unwrap_or(0) as isize;
        let next = at.saturating_add(by).clamp(0, self.shown.len() as isize - 1);
        self.list.select(Some(next as usize));
    }

    pub(super) fn receive(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Loaded::All(list) => {
                    self.loading = false;
                    if !list.is_empty() {
                        self.all = merge(list, query::installed());
                        self.refilter();
                    }
                }
                Loaded::Updates(u) => {
                    self.updates = u;
                    self.refilter();
                }
                Loaded::Info(name, props) => {
                    self.info.insert(name, props);
                }
            }
        }
        let name = self.current().map(|p| p.name.clone()).unwrap_or_default();
        if name != self.asked {
            self.asked = name.clone();
            self.scroll = 0;
            if !name.is_empty() && !self.info.contains_key(&name) {
                let tx = self.tx.clone();
                thread::spawn(move || {
                    let mut props = query::info(&name).unwrap_or_default();
                    let users: Vec<String> = exec::capture("xbps-query", &["-X", &name])
                        .unwrap_or_default()
                        .lines()
                        .map(|l| query::name_version(l.trim()).0.to_string())
                        .collect();
                    if !users.is_empty() {
                        props.push(("required_by".into(), users));
                    }
                    let _ = tx.send(Loaded::Info(name, props));
                });
            }
        }
    }

    /// Returns false to quit.
    pub(super) fn key(&mut self, key: KeyEvent, term: &mut DefaultTerminal) -> io::Result<bool> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('c') if ctrl => return Ok(false),
            KeyCode::Down => self.step(1),
            KeyCode::Up => self.step(-1),
            KeyCode::PageDown => self.step(15),
            KeyCode::PageUp => self.step(-15),
            KeyCode::Tab => {
                let at = VIEWS.iter().position(|v| v.0 == self.view).unwrap_or(0);
                self.view = VIEWS[(at + 1) % VIEWS.len()].0;
                self.refilter();
            }
            KeyCode::Esc if self.typing => self.typing = false,
            KeyCode::Enter => self.act(Action::Install, term)?,
            KeyCode::Backspace if self.typing => {
                self.query.pop();
                self.refilter();
            }
            KeyCode::Char(c) if self.typing && !ctrl => {
                self.query.push(c);
                self.refilter();
            }
            KeyCode::Char('q') => return Ok(false),
            KeyCode::Char('/') => self.typing = true,
            KeyCode::Esc => {
                self.query.clear();
                self.marked.clear();
                self.refilter();
            }
            KeyCode::Char('d') => self.scroll = self.scroll.saturating_add(3),
            KeyCode::Char('u') => self.scroll = self.scroll.saturating_sub(3),
            KeyCode::Char('j') => self.step(1),
            KeyCode::Char('k') => self.step(-1),
            KeyCode::Char('g') => self.step(isize::MIN / 2),
            KeyCode::Char('G') => self.step(isize::MAX / 2),
            KeyCode::Char(' ') => {
                if let Some(name) = self.current().map(|p| p.name.clone()) {
                    if !self.marked.remove(&name) {
                        self.marked.insert(name);
                    }
                    self.step(1);
                }
            }
            KeyCode::Char('i') => self.act(Action::Install, term)?,
            KeyCode::Char('x') => self.act(Action::Remove, term)?,
            KeyCode::Char('U') => self.act(Action::Upgrade, term)?,
            _ => {}
        }
        Ok(true)
    }

    /// Leave the UI, let xbps talk to the user, then come back and reload.
    pub(super) fn act(&mut self, action: Action, term: &mut DefaultTerminal) -> io::Result<()> {
        let names: Vec<String> = if self.marked.is_empty() {
            self.current().map(|p| p.name.clone()).into_iter().collect()
        } else {
            self.marked.iter().cloned().collect()
        };
        if names.is_empty() && !matches!(action, Action::Upgrade) {
            return Ok(());
        }
        ratatui::restore();
        let ok = match action {
            // plain install skips outdated packages, so update those
            Action::Install if names.iter().any(|n| self.updates.contains_key(n)) => {
                exec::sudo_run("xbps-install", &["-Su"], &names)
            }
            Action::Install => exec::install(&names),
            Action::Remove => exec::remove(&names),
            Action::Upgrade => exec::upgrade(),
        };
        println!("\n{} Press Enter to go back.", if ok { "Done." } else { "Not completed." });
        io::stdin().read_line(&mut String::new())?;
        *term = ratatui::init();
        if ok {
            self.marked.clear();
            self.info.clear();
            self.asked.clear();
            self.updates.clear();
            self.all = merge(std::mem::take(&mut self.all), query::installed());
            self.refilter();
            self.loading = true;
            self.load();
        }
        Ok(())
    }

}

pub(super) fn pattern(query: &str) -> Pattern {
    Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart)
}

/// Repository list plus installed-only packages (local builds), with fresh flags.
fn merge(repo: Vec<Entry>, installed: Vec<Entry>) -> Vec<Entry> {
    let mut map: std::collections::BTreeMap<String, Entry> = repo
        .into_iter()
        .map(|mut p| {
            p.installed = false;
            (p.name.clone(), p)
        })
        .collect();
    for p in installed {
        map.insert(p.name.clone(), p);
    }
    map.into_values().collect()
}
