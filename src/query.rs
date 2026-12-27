//! Read-only package queries.

use std::collections::HashMap;

use crate::exec::capture;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub version: String,
    pub desc: String,
    pub installed: bool,
}

/// "foo-bar-1.2_1" -> ("foo-bar", "1.2_1")
pub fn name_version(s: &str) -> (&str, &str) {
    s.rsplit_once('-').unwrap_or((s, ""))
}

/// Lines of `xbps-query -Rs` / `-l`: "<state> <pkgver> <description>"
pub fn parse_list(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let (state, rest) = line.split_once(' ')?;
            let rest = rest.trim_start();
            let (pkgver, desc) = rest.split_once(' ').unwrap_or((rest, ""));
            let (name, version) = name_version(pkgver);
            Some(Entry {
                name: name.into(),
                version: version.into(),
                desc: desc.trim().into(),
                installed: matches!(state, "[*]" | "ii"),
            })
        })
        .collect()
}

/// `xbps-install -un` lines: "<pkgver> <action> <arch> <repo> ..."
pub fn parse_updates(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            let pkgver = f.next()?;
            if !matches!(f.next()?, "update" | "downgrade") {
                return None;
            }
            let (name, version) = name_version(pkgver);
            Some((name.to_string(), version.to_string()))
        })
        .collect()
}

pub fn search(term: &str) -> Vec<Entry> {
    let mut list = parse_list(&capture("xbps-query", &["-Rs", term]).unwrap_or_default());
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

pub fn installed() -> Vec<Entry> {
    let mut list = parse_list(&capture("xbps-query", &["-l"]).unwrap_or_default());
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

pub fn updates() -> HashMap<String, String> {
    parse_updates(&capture("xbps-install", &["-Mun"]).unwrap_or_default())
}

/// Properties of a package, installed database first, then repositories.
pub fn info(name: &str) -> Option<Vec<(String, Vec<String>)>> {
    let text = capture("xbps-query", &["-S", name])
        .or_else(|| capture("xbps-query", &["-R", name]))?;
    Some(parse_info(&text))
}

/// "key: value", or "key:" followed by tab-indented entries.
pub fn parse_info(text: &str) -> Vec<(String, Vec<String>)> {
    let mut props: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        if line.starts_with(char::is_whitespace) {
            if let Some((_, values)) = props.last_mut() {
                values.push(line.trim().to_string());
            }
        } else if let Some((key, value)) = line.split_once(':') {
            let value = value.trim();
            let values = if value.is_empty() { vec![] } else { vec![value.to_string()] };
            props.push((key.to_string(), values));
        }
    }
    props
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_lines() {
        let l = parse_list("[*] foo-bar-1.0_1  A tool\n[-] baz-2_1 x\nii qux-3_1 y\n");
        assert_eq!(l[0].name, "foo-bar");
        assert_eq!(l[0].desc, "A tool");
        assert!(l[0].installed && !l[1].installed && l[2].installed);
    }

    #[test]
    fn update_lines() {
        let u = parse_updates("a-2_1 update x86_64 repo 1 1\nb-1_1 install x86_64 repo 1 1\n");
        assert_eq!(u.len(), 1);
        assert_eq!(u["a"], "2_1");
    }

    #[test]
    fn info_props() {
        let p = parse_info("pkgver: a-1_1\nrun_depends:\n\tx>=1\n\ty>=1\nstate: installed\n");
        assert_eq!(p[1].1, ["x>=1", "y>=1"]);
        assert_eq!(p[2].1, ["installed"]);
    }
}
