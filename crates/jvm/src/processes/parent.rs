//! The process that started this one to compile a group of the files, and what it is asked.

use super::group::NAMES;
use std::fs::File;
use std::io::{BufRead, BufReader, Error, Write};

/// The end of the talk in a group's process: it tells on stdout and hears the answers on what was
/// its stdin.
pub struct Parent {
    answers: File,
}

impl Parent {
    /// Takes the answers from stdin, which a macro then finds at its end; on Windows stdin stays.
    pub fn take_stdin() -> Result<Parent, String> {
        let answers = answers().map_err(|e| format!("taking the answers from stdin: {e}"))?;
        Ok(Parent { answers })
    }

    /// Tells the names `told` of this group's files, and returns those of all groups; `None` where
    /// some group tells none, as its files are refused. Ends this process when the parent is gone,
    /// as nothing will be written.
    pub fn exchange_names(&self, told: &str) -> Option<String> {
        let Some(answer) = self.ask(&format!("{NAMES}{told}")) else { std::process::exit(1) };
        Some(answer.strip_prefix(NAMES)?.to_owned())
    }

    /// Writes line `line` to stdout and reads the line that answers it; `None` when the parent is
    /// gone.
    pub fn ask(&self, line: &str) -> Option<String> {
        let mut stdout = std::io::stdout();
        writeln!(stdout, "{line}").and_then(|()| stdout.flush()).ok()?;
        let mut answer = String::new();
        let read = BufReader::new(&self.answers).read_line(&mut answer).ok()?;
        (read > 0).then(|| answer.trim_end().to_owned())
    }
}

/// Moves stdin to a file of its own and leaves an empty one in its place.
#[cfg(unix)]
fn answers() -> Result<File, Error> {
    use std::os::fd::AsFd;
    let answers = std::io::stdin().as_fd().try_clone_to_owned()?;
    nix::unistd::dup2_stdin(File::open("/dev/null")?)?;
    Ok(File::from(answers))
}

/// Opens stdin a second time.
#[cfg(windows)]
fn answers() -> Result<File, Error> {
    use std::os::windows::io::AsHandle;
    Ok(File::from(std::io::stdin().as_handle().try_clone_to_owned()?))
}
