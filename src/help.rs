//! The two help screens.

use crate::print;

/// (short form, word form, description)
pub type Rows = &'static [(&'static str, &'static str, &'static str)];

pub const BASIC: Rows = &[
    ("vx", "", "browse everything"),
    ("vx <pkg>", "vx info <pkg>", "details"),
    ("vx -s <word>", "vx search <word>", "search"),
    ("", "", ""),
    ("vx -i <pkg>", "vx add <pkg>", "install"),
    ("vx -r <pkg>", "vx rm <pkg>", "remove"),
    ("vx -u", "vx up", "update system"),
    ("vx -c", "vx clean", "free disk space"),
];

pub const MORE: Rows = &[
    ("", "vx ls [word]", "installed packages"),
    ("", "vx files <pkg>", "files in a package"),
    ("", "vx owns <file>", "who owns this file"),
    ("vx -x <pkg>", "vx rdeps <pkg>", "what needs it"),
    ("vx -d [date]", "vx log [date]", "install history"),
    ("vx -k list", "vx kernel", "old kernels"),
    ("vx -k remove <ver>", "vx kernel rm <ver>", "delete a kernel"),
    ("vx -m", "vx mirror", "change mirror"),
    ("", "", ""),
    ("vx -l new <pkg>", "vx src new <pkg>", "create template"),
    ("vx -l edit <pkg>", "vx src edit <pkg>", "edit template"),
    ("vx -l checksum <pkg>", "vx src sum <pkg>", "update checksum"),
    ("vx -l build <pkg>", "vx src build <pkg>", "build"),
    ("vx -l install <pkg>", "vx src add <pkg>", "install your build"),
    ("vx -l clean <pkg>", "vx src clean <pkg>", "remove build files"),
];

pub fn show(rows: Rows, hint: &str) {
    print::line("");
    for (short, word, text) in rows {
        if text.is_empty() {
            print::line("");
        } else {
            print::line(&format!(
                "  {}  {}  {text}",
                print::paint("36", &format!("{short:<20}")),
                print::paint("32", &format!("{word:<20}")),
            ));
        }
    }
    print::line(&format!("\n  {}\n", print::paint("2", hint)));
}
