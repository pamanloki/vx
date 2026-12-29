//! The Clean tab: package cache, orphans and old kernels.

use crate::exec;

#[derive(Clone)]
pub(super) enum Item {
    Cache,
    Orphans,
    Kernel(String),
}

#[derive(Default)]
pub(super) struct Junk {
    pub(super) cache_files: usize,
    pub(super) cache_bytes: u64,
    pub(super) orphans: Vec<String>,
    pub(super) kernels: Vec<String>,
    pub(super) boot: String,
}

fn lines(program: &str, args: &[&str]) -> Vec<String> {
    exec::capture(program, args)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

pub(super) fn scan() -> Junk {
    let mut junk = Junk {
        orphans: lines("xbps-query", &["-O"]),
        // vkpurge leaves out the running kernel and those owned by packages
        kernels: lines("vkpurge", &["list"]),
        boot: lines("df", &["-h", "/boot"]).pop().unwrap_or_default(),
        ..Junk::default()
    };
    for entry in std::fs::read_dir("/var/cache/xbps")
        .into_iter()
        .flatten()
        .flatten()
    {
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            junk.cache_files += 1;
            junk.cache_bytes += meta.len();
        }
    }
    junk
}

impl Junk {
    pub(super) fn items(&self) -> Vec<Item> {
        let mut items = vec![Item::Cache, Item::Orphans];
        items.extend(self.kernels.iter().cloned().map(Item::Kernel));
        items
    }
}

pub(super) fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}
