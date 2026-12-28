//! The part of a run one process of several writes: the output of a group of the files.

use crate::ClassBytes;
use std::collections::{BTreeSet, HashSet};
use std::io::{BufRead, Write};
use syntax::config::FileGroup;
use syntax::diag::Diagnostics;
use syntax::source::{SourceFile, Sources};
use typer::sbt::Dependencies;

/// The start of the line a process writes to stdout when its files are accepted, before the Java
/// enums they seal, and of the one it reads back from stdin when all processes' files are, with the
/// enums of all; it starts with a control character, which no program output is mistaken for.
pub const ACCEPTED: &str = "\u{1}scivolo: group accepted";

/// The line a process writes to stdout when its files are refused, and the one it reads back from
/// stdin when some process's files are.
pub const REFUSED: &str = "\u{1}scivolo: group refused";

/// The start of the line that tells the names a process's files met (`Typer::agree_on_names`), and
/// of the one that answers with those of all processes.
pub const NAMES: &str = "\u{1}scivolo: group names";

/// Tells the process that started this one the names `told` of this group's files, and returns
/// those of all groups; `None` where some group tells none, as its files are refused. Ends this
/// process when the one that started it is gone, as nothing will be written.
pub fn exchange_names(told: &str) -> Option<String> {
    let Some(answer) = ask(&format!("{NAMES}{told}")) else { std::process::exit(1) };
    Some(answer.strip_prefix(NAMES)?.to_owned())
}

/// Writes line `line` to stdout and reads the line that answers it from stdin; `None` when the
/// process that started this one is gone.
fn ask(line: &str) -> Option<String> {
    let mut stdout = std::io::stdout();
    writeln!(stdout, "{line}").and_then(|()| stdout.flush()).ok()?;
    let mut answer = String::new();
    let read = std::io::stdin().lock().read_line(&mut answer).ok()?;
    (read > 0).then(|| answer.trim_end().to_owned())
}

/// The files of a run, by index, whose output this process writes (`--file-group`).
pub struct Group {
    members: Vec<usize>,
}

impl Group {
    /// Determines the members of `group` among `sources`, the run's Scala files.
    pub fn new(group: FileGroup, sources: &[SourceFile]) -> Group {
        Group { members: group.members(sources.iter().map(|s| s.text.as_str())) }
    }

    /// Whether the group holds file `file`.
    pub fn contains(&self, file: usize) -> bool {
        self.members.binary_search(&file).is_ok()
    }

    /// Keeps of `classes` those of the group's files, and of `deps` what Zinc learns of them.
    pub fn keep_classes(&self, classes: &mut Vec<ClassBytes>, deps: &mut Dependencies) {
        classes.retain(|c| self.contains(c.source));
        let names: HashSet<&str> =
            classes.iter().filter_map(|c| c.non_local.as_ref()).map(|n| n.name.as_str()).collect();
        deps.classes.retain(|d| names.contains(d.from.as_str()));
        deps.binaries.retain(|d| self.contains(d.source));
        deps.used.retain(|u| names.contains(u.class.as_str()));
        deps.apis.retain(|h| names.contains(h.name.as_str()));
    }

    /// Keeps of `warnings` on `sources` those a pass of the frontend over the files reported at a
    /// file of the group, wherever their position, and of the others those in the group's files
    /// and those without a position; the process that started this one prints each text once.
    /// Refuses `sources` that do not fit in one run.
    pub fn keep_warnings(&self, warnings: &mut Diagnostics, sources: &[SourceFile]) -> Result<(), String> {
        let located = Sources::new(sources)?;
        warnings.items.retain(|d| match d.reported {
            Some(at) => self.contains(at.file),
            None => d.offset.is_none_or(|o| self.contains(located.index(o))),
        });
        Ok(())
    }

    /// Names the files of `sources`, the run's Scala files, of the other groups.
    pub fn others<'a>(&self, sources: &'a [SourceFile]) -> Vec<&'a str> {
        let others = sources.iter().enumerate().filter(|&(i, _)| !self.contains(i));
        others.map(|(_, f)| f.name.as_str()).collect()
    }

    /// Tells the process that started this one whether the group's files are `accepted`, and the
    /// Java enums `sealed` they seal; returns those of all groups if all are accepted, none when
    /// that process is gone.
    pub fn agree(&self, accepted: bool, sealed: &BTreeSet<String>) -> Option<BTreeSet<String>> {
        let names: Vec<&str> = sealed.iter().map(String::as_str).collect();
        let line = if accepted { format!("{ACCEPTED} {}", names.join(" ")) } else { REFUSED.to_owned() };
        let answer = ask(&line)?;
        Some(answer.strip_prefix(ACCEPTED)?.split_whitespace().map(str::to_owned).collect())
    }

    /// Runs `agree` for `sealed`, the Java enums each run of this process seals, the first run with
    /// the other groups' files, and marks in `classes`, the group's, those the other groups seal, as
    /// one run of all files does; determines whether all files are accepted. A process of several
    /// runs types all bodies, so its classes are marked already.
    pub fn agree_on_classes(
        &self,
        accepted: bool,
        sealed: &[BTreeSet<String>],
        classes: &mut [ClassBytes],
    ) -> Result<bool, String> {
        let own = sealed.first().cloned().unwrap_or_default();
        let Some(all) = self.agree(accepted, &own) else { return Ok(false) };
        let others: BTreeSet<String> = all.difference(&own).cloned().collect();
        if sealed.len() == 1 && !others.is_empty() {
            classes.iter_mut().try_for_each(|c| classfile::seal_enums(&mut c.bytes, &others))?;
        }
        Ok(true)
    }
}
