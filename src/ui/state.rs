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

use super::clean::{self, Item, Junk};
use super::job::Job;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum View {
    All,
    Installed,
    Updates,
    Clean,
}

pub(super) const VIEWS: [(View, &str); 4] = [
    (View::Installed, "Installed"),
    (View::All, "All"),
    (View::Updates, "Updates"),
    (View::Clean, "Clean"),
];

pub(super) enum Loaded {
    All(Vec<Entry>),
    Updates(HashMap<String, String>),
    Info(String, Vec<(String, Vec<String>)>),
    Junk(Junk),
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
    pub(super) help: bool,
    pub(super) marked: BTreeSet<String>,
    pub(super) info: HashMap<String, Vec<(String, Vec<String>)>>,
    pub(super) asked: String,
    pub(super) scroll: u16,
    pub(super) loading: bool,
    pub(super) job: Option<Job>,
    pub(super) junk: Option<Junk>,
    pub(super) clean_at: usize,
    pub(super) marked_kernels: BTreeSet<String>,
    /// a cleanup waiting for "y"
    pub(super) confirm: Option<(String, Vec<String>)>,
    pub(super) error: String,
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
            typing: false,
            help: false,
            marked: BTreeSet::new(),
            info: HashMap::new(),
            asked: String::new(),
            scroll: 0,
            loading: true,
            job: None,
            junk: None,
            clean_at: 0,
            marked_kernels: BTreeSet::new(),
            confirm: None,
            error: String::new(),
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
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(Loaded::Junk(clean::scan()));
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
                View::Clean => false,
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
        let next = at
            .saturating_add(by)
            .clamp(0, self.shown.len() as isize - 1);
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
                Loaded::Junk(junk) => {
                    self.marked_kernels.retain(|k| junk.kernels.contains(k));
                    self.clean_at = self.clean_at.min(junk.items().len() - 1);
                    self.junk = Some(junk);
                }
                Loaded::Info(name, props) => {
                    self.info.insert(name, props);
                }
            }
        }
        if self.job.as_mut().is_some_and(Job::poll) {
            self.reload();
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
        if self.job.is_some() {
            self.job_key(key.code, ctrl);
            return Ok(true);
        }
        self.error.clear();
        if std::mem::take(&mut self.help) {
            return Ok(true);
        }
        if let Some((_, command)) = self.confirm.take() {
            if key.code == KeyCode::Char('y') {
                self.start(&command[0], &command[1..], term)?;
            }
            return Ok(true);
        }
        if !self.typing {
            match key.code {
                KeyCode::Char('?') => {
                    self.help = true;
                    return Ok(true);
                }
                KeyCode::Char('r') => {
                    if !self.loading {
                        self.reload();
                    }
                    return Ok(true);
                }
                KeyCode::Char(c @ '1'..='4') => {
                    self.view = VIEWS[c as usize - '1' as usize].0;
                    self.refilter();
                    return Ok(true);
                }
                _ => {}
            }
        }
        if self.view == View::Clean && !(ctrl || key.code == KeyCode::Tab) {
            return Ok(self.clean_key(key.code));
        }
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
            KeyCode::Char('d' | 'J') => self.scroll = self.scroll.saturating_add(3),
            KeyCode::Char('u' | 'K') => self.scroll = self.scroll.saturating_sub(3),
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

    /// Run xbps inside the panel; it asks its own questions there.
    pub(super) fn act(&mut self, action: Action, term: &mut DefaultTerminal) -> io::Result<()> {
        let mut names: Vec<String> = if self.marked.is_empty() {
            self.current().map(|p| p.name.clone()).into_iter().collect()
        } else {
            self.marked.iter().cloned().collect()
        };
        if matches!(action, Action::Upgrade) {
            names.clear();
        } else if names.is_empty() {
            return Ok(());
        }
        let flags: &[&str] = match action {
            // plain install skips outdated packages, so update those
            Action::Install if names.iter().any(|n| self.updates.contains_key(n)) => {
                &["xbps-install", "-Su"]
            }
            Action::Install => &["xbps-install", "-S"],
            Action::Remove => &["xbps-remove", "-R"],
            Action::Upgrade => &["xbps-install", "-Su"],
        };
        let mut args: Vec<String> = flags[1..].iter().map(|f| f.to_string()).collect();
        args.append(&mut names);
        self.start(flags[0], &args, term)
    }

    fn start(
        &mut self,
        program: &str,
        args: &[String],
        term: &mut DefaultTerminal,
    ) -> io::Result<()> {
        let mut command = exec::elevated(program);
        command.args(args);
        let size = term.size()?;
        let (columns, rows) = super::draw::panel_size(size);
        let title = format!("{program} {}", args.join(" "));
        match Job::start(title, &command, columns, rows) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = format!("cannot run script (util-linux): {e}"),
        }
        Ok(())
    }

    fn job_key(&mut self, code: KeyCode, ctrl: bool) {
        let Some(job) = &mut self.job else {
            return;
        };
        match code {
            KeyCode::PageUp => job.back = (job.back + 5).min(job.screen.lines.len()),
            KeyCode::PageDown => job.back = job.back.saturating_sub(5),
            KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q') if job.ok.is_some() => {
                if job.ok == Some(true) {
                    self.marked.clear();
                    self.marked_kernels.clear();
                }
                self.job = None;
            }
            // the terminal turns this into an interrupt for the command
            KeyCode::Char('c') if ctrl => job.send(b"\x03"),
            KeyCode::Char(c) if !ctrl => job.send(c.encode_utf8(&mut [0; 4]).as_bytes()),
            KeyCode::Enter => job.send(b"\r"),
            KeyCode::Backspace => job.send(b"\x7f"),
            _ => {}
        }
    }

    fn clean_key(&mut self, code: KeyCode) -> bool {
        let Some(junk) = &self.junk else {
            return code != KeyCode::Char('q');
        };
        let items = junk.items();
        let last = items.len() - 1;
        match code {
            KeyCode::Char('q') => return false,
            KeyCode::Down | KeyCode::Char('j') => self.clean_at = (self.clean_at + 1).min(last),
            KeyCode::Up | KeyCode::Char('k') => self.clean_at = self.clean_at.saturating_sub(1),
            KeyCode::Char(' ') => {
                if let Item::Kernel(version) = &items[self.clean_at] {
                    if !self.marked_kernels.remove(version) {
                        self.marked_kernels.insert(version.clone());
                    }
                    self.clean_at = (self.clean_at + 1).min(last);
                }
            }
            KeyCode::Char('g') => self.clean_at = 0,
            KeyCode::Char('G') => self.clean_at = last,
            KeyCode::Char('a') => self.marked_kernels = junk.kernels.iter().cloned().collect(),
            KeyCode::Enter => {
                let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
                self.confirm = match &items[self.clean_at] {
                    Item::Cache => Some((
                        "remove outdated files from the cache".into(),
                        words(&["xbps-remove", "-O"]),
                    )),
                    Item::Orphans if junk.orphans.is_empty() => None,
                    Item::Orphans => Some((
                        "remove orphaned packages".into(),
                        words(&["xbps-remove", "-o"]),
                    )),
                    Item::Kernel(version) => {
                        let mut versions: Vec<String> =
                            self.marked_kernels.iter().cloned().collect();
                        if versions.is_empty() {
                            versions.push(version.clone());
                        }
                        let question = format!("remove kernel {}", versions.join(", "));
                        let mut command = words(&["vkpurge", "rm"]);
                        command.extend(versions);
                        Some((question, command))
                    }
                };
            }
            _ => {}
        }
        true
    }

    fn reload(&mut self) {
        self.info.clear();
        self.asked.clear();
        self.updates.clear();
        self.junk = None;
        self.all = merge(std::mem::take(&mut self.all), query::installed());
        self.refilter();
        self.loading = true;
        self.load();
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
