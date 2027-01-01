//! Running external programs, with root rights when needed.

use std::process::{Command, Stdio};

pub fn capture(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn is_root() -> bool {
    capture("id", &["-u"]).is_some_and(|s| s.trim() == "0")
}

fn in_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

/// Command that runs with root rights (directly, via sudo, or via doas).
pub fn elevated(program: &str) -> Command {
    if is_root() {
        return Command::new(program);
    }
    let helper = if !in_path("sudo") && in_path("doas") { "doas" } else { "sudo" };
    let mut cmd = Command::new(helper);
    cmd.arg(program);
    cmd
}

/// Run attached to the terminal. xbps asks its own confirmations.
pub fn run(mut cmd: Command) -> bool {
    match cmd.status() {
        Ok(status) => status.success(),
        Err(e) => {
            eprintln!("vpx: cannot run {:?}: {e}", cmd.get_program());
            false
        }
    }
}

pub fn sudo_run<S: AsRef<str>>(program: &str, flags: &[&str], names: &[S]) -> bool {
    let mut cmd = elevated(program);
    cmd.args(flags).args(names.iter().map(|s| s.as_ref()));
    run(cmd)
}

pub fn install<S: AsRef<str>>(names: &[S]) -> bool {
    sudo_run("xbps-install", &["-S"], names)
}

pub fn remove<S: AsRef<str>>(names: &[S]) -> bool {
    sudo_run("xbps-remove", &["-R"], names)
}

pub fn upgrade() -> bool {
    sudo_run::<&str>("xbps-install", &["-Su"], &[])
}
