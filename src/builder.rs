//! Helpers around xbps-src. Works from any directory inside a void-packages tree,
//! or from anywhere when $VPX_DISTDIR (or $XBPS_DISTDIR) is set.

use std::{env, fs, path::PathBuf, process::Command};

use crate::exec;

fn distdir() -> Result<PathBuf, String> {
    let mut dir = env::current_dir().map_err(|e| e.to_string())?;
    loop {
        if dir.join("xbps-src").is_file() {
            return Ok(dir);
        }
        if !dir.pop() {
            break;
        }
    }
    ["VPX_DISTDIR", "XBPS_DISTDIR"]
        .iter()
        .filter_map(env::var_os)
        .map(PathBuf::from)
        .find(|d| d.join("xbps-src").is_file())
        .ok_or_else(|| "void-packages not found (cd there or set VPX_DISTDIR)".into())
}

fn check_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && !name.starts_with(['-', '.'])
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c));
    ok.then_some(()).ok_or_else(|| format!("invalid package name: {name}"))
}

fn template(root: &std::path::Path, name: &str) -> Result<PathBuf, String> {
    let path = root.join("srcpkgs").join(name).join("template");
    path.is_file()
        .then_some(path)
        .ok_or_else(|| format!("no template for {name}"))
}

fn edit(path: PathBuf, chosen: Option<&str>) -> bool {
    let editor = chosen
        .map(str::to_string)
        .ok_or(())
        .or_else(|_| env::var("VISUAL"))
        .or_else(|_| env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".into());
    let mut words = editor.split_whitespace();
    let mut cmd = Command::new(words.next().unwrap_or("vi"));
    cmd.args(words).arg(path);
    exec::run(cmd)
}

fn skeleton(name: &str) -> String {
    format!(
        r#"# Template file for '{name}'
pkgname={name}
version=0.1.0
revision=1
build_style=
short_desc=""
maintainer=""
license=""
homepage=""
distfiles=""
checksum=
"#
    )
}

pub fn run(action: &str, name: &str, editor: Option<&str>) -> Result<bool, String> {
    check_name(name)?;
    let root = distdir()?;
    let xbps_src = |args: &[&str]| {
        let mut cmd = Command::new("./xbps-src");
        cmd.current_dir(&root).args(args);
        exec::run(cmd)
    };

    match action {
        "new" => {
            let dir = root.join("srcpkgs").join(name);
            if dir.exists() {
                return Err(format!("{name} already exists"));
            }
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let path = dir.join("template");
            fs::write(&path, skeleton(name)).map_err(|e| e.to_string())?;
            Ok(edit(path, editor))
        }
        "edit" => Ok(edit(template(&root, name)?, editor)),
        "build" => {
            template(&root, name)?;
            Ok(xbps_src(&["pkg", name]))
        }
        "clean" => {
            template(&root, name)?;
            Ok(xbps_src(&["clean", name]))
        }
        "sum" => {
            template(&root, name)?;
            let mut cmd = Command::new("xgensum");
            cmd.current_dir(&root).args(["-i", name]);
            Ok(exec::run(cmd))
        }
        "add" => {
            template(&root, name)?;
            let mut repos = vec![root.join("hostdir/binpkgs")];
            repos.push(repos[0].join("nonfree"));
            // branch repositories: hostdir/binpkgs/<branch>[/nonfree]
            if let Ok(entries) = fs::read_dir(&repos[0]) {
                for e in entries.flatten().filter(|e| e.path().is_dir()) {
                    repos.push(e.path());
                    repos.push(e.path().join("nonfree"));
                }
            }
            let mut cmd = exec::elevated("xbps-install");
            for repo in repos.iter().filter(|r| r.is_dir()) {
                cmd.arg("--repository").arg(repo);
            }
            cmd.arg(name);
            Ok(exec::run(cmd))
        }
        _ => Err(format!("unknown src action: {action}")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert!(super::check_name("gtk+3").is_ok());
        assert!(super::check_name("../x").is_err());
        assert!(super::check_name("-f").is_err());
    }
}
