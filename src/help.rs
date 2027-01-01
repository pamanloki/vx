//! The two help screens.

use crate::print;

/// (short form, word form, description)
pub type Rows = &'static [(&'static str, &'static str, &'static str)];

pub const BASIC: Rows = &[
    ("vpx", "", "browse everything"),
    ("vpx <pkg>", "vpx info <pkg>", "details"),
    ("vpx -s <word>", "vpx search <word>", "search"),
    ("", "", ""),
    ("vpx -i <pkg>", "vpx add <pkg>", "install"),
    ("vpx -r <pkg>", "vpx rm <pkg>", "remove"),
    ("vpx -u", "vpx up", "update system"),
    ("vpx -c", "vpx clean", "free disk space"),
];

pub const MORE: Rows = &[
    ("", "vpx ls [word]", "installed packages"),
    ("", "vpx files <pkg>", "files in a package"),
    ("", "vpx owns <file>", "who owns this file"),
    ("vpx -x <pkg>", "vpx rdeps <pkg>", "what needs it"),
    ("vpx -d [date]", "vpx log [date]", "install history"),
    ("vpx -k list", "vpx kernel", "old kernels"),
    ("vpx -k remove <ver>", "vpx kernel rm <ver>", "delete a kernel"),
    ("vpx -m", "vpx mirror", "change mirror"),
    ("", "", ""),
    ("vpx -l new <pkg>", "vpx src new <pkg>", "create template"),
    ("vpx -l edit <pkg>", "vpx src edit <pkg>", "edit template"),
    ("vpx -l checksum <pkg>", "vpx src sum <pkg>", "update checksum"),
    ("vpx -l build <pkg>", "vpx src build <pkg>", "build"),
    ("vpx -l install <pkg>", "vpx src add <pkg>", "install your build"),
    ("vpx -l clean <pkg>", "vpx src clean <pkg>", "remove build files"),
];

pub fn show(rows: Rows, hint: &str) {
    print::line("");
    for (short, word, text) in rows {
        if text.is_empty() {
            print::line("");
        } else {
            print::line(&format!(
                "  {}  {}  {text}",
                print::paint("36", &format!("{short:<22}")),
                print::paint("32", &format!("{word:<22}")),
            ));
        }
    }
    print::line(&format!("\n  {}\n", print::paint("2", hint)));
}
