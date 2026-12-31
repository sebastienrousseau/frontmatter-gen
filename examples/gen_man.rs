// Copyright © 2026 frontmatter-gen contributors. All rights reserved.
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Writes the manual pages of `fmg` from the definition of its command
//! line, so that they always say what `--help` says.
//!
//! Nothing that it writes is committed; `make man` runs it.
//!
//! ```text
//! cargo run --features cli --example gen_man -- [DIRECTORY]
//! ```
//!
//! The pages are `fmg.1` and one for each command, such as
//! `fmg-extract.1`. The default directory is `target/man`.

use clap::{Command, CommandFactory};
use clap_mangen::Man;
use frontmatter_gen::cli::Cli;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// What the definition of the command line does not say about `fmg`.
const FMG: &str = r#".SH EXIT STATUS
.TP
.B 0
The command did its work, or the help text or version was printed.
.TP
.B 1
Something failed: an argument is wrong, a file cannot be read or written,
the front matter cannot be parsed, or a required field is missing.
The reason is on the standard error.
.SH ENVIRONMENT
.TP
.B RUST_LOG
How much to log on the standard error:
.BR off ", " error ", " warn ", " info ", " debug " or " trace .
The default is
.BR debug .
.SH EXAMPLES
Print the front matter of a page, without log lines:
.PP
.EX
$ RUST_LOG=error fmg extract post.md
.EE
.PP
Write the front matter of a page to a JSON file:
.PP
.EX
$ fmg extract post.md \-\-format json \-\-output meta.json
.EE
.PP
Check that a page has a title and a date, without log lines:
.PP
.EX
$ RUST_LOG=error fmg validate post.md \-\-required title,date
Validation successful!
.EE
.SH REPORTING BUGS
Report a bug at <https://github.com/sebastienrousseau/frontmatter\-gen/issues>.
.SH SEE ALSO
.BR fmg\-extract (1),
.BR fmg\-validate (1)
.PP
The documentation of the library: <https://docs.rs/frontmatter\-gen>
"#;

/// What stands at the end of the page of each command of `fmg`.
const COMMAND: &str = r#".SH SEE ALSO
.BR fmg (1)
for the exit status, the environment, examples and where to report bugs
"#;

/// Writes the page of `cmd` into `out`, with `sections` at its end.
fn write_page(
    cmd: Command,
    sections: &str,
    out: &Path,
) -> io::Result<()> {
    let has_commands = cmd.has_subcommands();
    let man = Man::new(cmd)
        .source(concat!("fmg ", env!("CARGO_PKG_VERSION")))
        // clap_mangen does not quote an empty date, and man would take the
        // source for it.
        .date(" ")
        .manual("User Commands");
    let mut page = Vec::new();
    man.render_title(&mut page)?;
    man.render_name_section(&mut page)?;
    man.render_synopsis_section(&mut page)?;
    man.render_description_section(&mut page)?;
    man.render_options_section(&mut page)?;
    if has_commands {
        man.render_subcommands_section(&mut page)?;
    }
    page.extend_from_slice(sections.as_bytes());

    let path = out.join(man.get_filename());
    fs::write(&path, page)?;
    println!("wrote {}", path.display());
    Ok(())
}

fn main() -> io::Result<()> {
    let out = env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("target/man"), PathBuf::from);
    fs::create_dir_all(&out)?;

    let mut fmg = Cli::command().disable_help_subcommand(true);
    fmg.build();
    for command in fmg.get_subcommands().cloned() {
        write_page(command, COMMAND, &out)?;
    }
    write_page(fmg, FMG, &out)
}
