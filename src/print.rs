//! Plain terminal output for the non-interactive commands.

use std::io::{IsTerminal, stdout};
use std::sync::OnceLock;

use crate::exec;
use crate::query::{self, Entry};

pub fn paint(code: &str, text: &str) -> String {
    static COLOR: OnceLock<bool> = OnceLock::new();
    let color = *COLOR
        .get_or_init(|| stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none());
    if color { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_string() }
}

/// Print a line; exit quietly when the pipe is closed (`vpx ls | head`).
pub fn line(text: &str) {
    use std::io::Write;
    if writeln!(stdout(), "{text}").is_err() {
        std::process::exit(0);
    }
}

pub fn packages(list: &[Entry]) -> bool {
    for p in list {
        let mark = if p.installed { paint("32", "●") } else { paint("2", "○") };
        line(&format!("{mark} {} {}", paint("1", &p.name), paint("2", &p.version)));
        if !p.desc.is_empty() {
            line(&format!("  {}", p.desc));
        }
    }
    !list.is_empty()
}

pub fn info(name: &str) -> bool {
    let Some(props) = query::info(name) else {
        eprintln!("vpx: package not found: {name}");
        return false;
    };
    const SHOWN: [(&str, &str); 11] = [
        ("pkgver", "version"),
        ("short_desc", "about"),
        ("homepage", "home"),
        ("license", "license"),
        ("maintainer", "maintainer"),
        ("repository", "repo"),
        ("installed_size", "size"),
        ("filename-size", "download"),
        ("state", "state"),
        ("install-date", "since"),
        ("run_depends", "depends"),
    ];
    for (key, label) in SHOWN {
        let Some((_, values)) = props.iter().find(|(k, _)| k == key) else {
            continue;
        };
        for (i, value) in values.iter().enumerate() {
            let label = if i == 0 { label } else { "" };
            line(&format!("{} {value}", paint("36", &format!("{label:>10}"))));
        }
    }
    true
}

/// Packages installed or updated on dates starting with `prefix`.
pub fn history(prefix: &str) -> bool {
    let text = exec::capture("xbps-query", &["-p", "install-date", "-s", ""]).unwrap_or_default();
    let mut rows: Vec<(String, &str)> = text
        .lines()
        .filter_map(|l| {
            let (pkgver, rest) = l.split_once(": ")?;
            let date = rest.get(..16)?;
            date.starts_with(prefix).then(|| (date.to_string(), pkgver))
        })
        .collect();
    rows.sort();
    // without a date, show the latest 30
    let skip = if prefix.is_empty() { rows.len().saturating_sub(30) } else { 0 };
    for (date, pkgver) in rows.iter().skip(skip) {
        line(&format!("{}  {pkgver}", paint("2", date)));
    }
    !rows.is_empty()
}
