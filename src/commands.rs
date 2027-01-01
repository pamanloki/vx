//! Maps command line arguments to actions.

use crate::{builder, exec, help, print, query, ui};

/// Short flags, rewritten to the word commands.
pub fn expand<'a>(args: &[&'a str]) -> Vec<&'a str> {
    let (head, rest): (&[&str], &[&'a str]) = match args {
        ["-s", r @ ..] => (&["search"], r),
        ["-f", r @ ..] => (&["info"], r),
        ["-i", r @ ..] => (&["add"], r),
        ["-r", r @ ..] => (&["rm"], r),
        ["-u", r @ ..] => (&["up"], r),
        ["-c", r @ ..] => (&["clean"], r),
        ["-t", r @ ..] => (&[], r),
        ["-d", r @ ..] => (&["log"], r),
        ["-m", r @ ..] => (&["mirror"], r),
        ["-x", r @ ..] => (&["rdeps"], r),
        ["-k", "list"] => (&["kernel"], &[]),
        ["-k", "remove", r @ ..] => (&["kernel", "rm"], r),
        ["-k", r @ ..] => (&["kernel"], r),
        ["-l", "checksum", r @ ..] => (&["src", "sum"], r),
        ["-l", "install" | "install-nonfree", r @ ..] => (&["src", "add"], r),
        ["-l", "install-custom", r @ ..] => (&["add-from"], r),
        ["-l", r @ ..] => (&["src"], r),
        _ => (&[], args),
    };
    head.iter().copied().chain(rest.iter().copied()).collect()
}

fn search(word: &str) -> Result<bool, String> {
    if print::packages(&query::search(word)) {
        Ok(true)
    } else {
        Err(format!("nothing matches '{word}'"))
    }
}

pub fn dispatch(args: &[&str]) -> Result<bool, String> {
    Ok(match args {
        [] => {
            ui::run().map_err(|e| e.to_string())?;
            true
        }
        ["help", "more"] => {
            help::show(help::MORE, "vpx help  for the basics");
            true
        }
        ["-h" | "--help" | "help"] => {
            help::show(help::BASIC, "no sudo needed · vpx help more  for the rest");
            true
        }
        ["-V" | "--version"] => {
            print::line(concat!("vpx ", env!("CARGO_PKG_VERSION")));
            true
        }
        ["add" | "i" | "install", names @ ..] if !names.is_empty() => exec::install(names),
        ["rm" | "r" | "remove", names @ ..] if !names.is_empty() => exec::remove(names),
        ["up" | "update" | "upgrade"] => exec::upgrade(),
        ["info", name] => print::info(name),
        ["ls"] => print::packages(&query::installed()),
        ["ls", word] => {
            let mut list = query::installed();
            list.retain(|p| p.name.contains(word));
            print::packages(&list)
        }
        ["files", name] => {
            match exec::capture("xbps-query", &["-f", name])
                .or_else(|| exec::capture("xbps-query", &["-Rf", name]))
            {
                Some(text) => {
                    print::line(text.trim_end());
                    true
                }
                None => return Err(format!("package not found: {name}")),
            }
        }
        ["owns", path] => match exec::capture("xbps-query", &["-o", path]) {
            Some(text) if !text.is_empty() => {
                print::line(text.trim_end());
                true
            }
            _ => return Err(format!("no installed package owns {path}")),
        },
        ["rdeps", name] => match exec::capture("xbps-query", &["-X", name])
            .filter(|t| !t.is_empty())
            .or_else(|| exec::capture("xbps-query", &["-RX", name]))
        {
            Some(text) => {
                print::line(text.trim_end());
                true
            }
            None => return Err(format!("package not found: {name}")),
        },
        ["log"] => print::history(""),
        ["log", date] => print::history(date),
        ["clean"] => exec::sudo_run::<&str>("xbps-remove", &["-oO"], &[]),
        ["kernel"] => {
            let mut cmd = std::process::Command::new("vkpurge");
            cmd.arg("list");
            exec::run(cmd)
        }
        ["kernel", "rm", versions @ ..] if !versions.is_empty() => {
            exec::sudo_run("vkpurge", &["rm"], versions)
        }
        ["mirror"] => exec::sudo_run::<&str>("xmirror", &[], &[]),
        ["add-from", repo, names @ ..] if !names.is_empty() => {
            let mut cmd = exec::elevated("xbps-install");
            cmd.arg("--repository").arg(repo).args(names);
            exec::run(cmd)
        }
        ["search", word] => search(word)?,
        ["src", action @ ("new" | "edit"), name, editor] => builder::run(action, name, Some(editor))?,
        ["src", action, name] => builder::run(action, name, None)?,
        ["add" | "i" | "install" | "rm" | "r" | "remove" | "up" | "update" | "upgrade" | "info" | "files" | "owns" | "rdeps" | "src" | "kernel" | "search" | "add-from" | "log" | "clean" | "mirror", ..] => {
            return Err("wrong arguments, try vpx help".into());
        }
        // exact name shows details, anything else searches
        [word] if !word.starts_with('-') => {
            if query::info(word).is_some() {
                print::info(word)
            } else {
                search(word)?
            }
        }
        _ => return Err("unknown command, try vpx help".into()),
    })
}
