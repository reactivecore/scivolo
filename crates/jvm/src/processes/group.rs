//! The part of a run one process of several writes: the output of a group of the files.

use super::parent::Parent;
use crate::ClassBytes;
use crate::suspended::is_suspension;
use lower::{Refusal, summary_text};
use std::collections::{BTreeSet, HashMap, HashSet};
use syntax::config::{Config, FileGroup, NamesExchange};
use syntax::diag::{Counted, Diagnostics};
use syntax::source::{SourceFile, Sources};
use typer::sbt::Dependencies;

/// The start of the line a process writes to stdout when its files are accepted, before the Java
/// enums they seal, and of the one it reads back from stdin when all processes' files are, with the
/// enums of all; it starts with a control character, which no program output is mistaken for.
pub const ACCEPTED: &str = "\u{1}scivolo: group accepted";

/// The line a process writes to stdout when its files are refused, and the one it reads back from
/// stdin when some process's files are.
pub const REFUSED: &str = "\u{1}scivolo: group refused";

/// The line a process writes to stdout when the output of its files depends on the bodies it left
/// out, so that one process has to compile all files.
pub const ALONE: &str = "\u{1}scivolo: one process";

/// The start of the line that tells the names a process's files met (`Typer::agree_on_names`), and
/// of the one that answers with those of all processes.
pub const NAMES: &str = "\u{1}scivolo: group names";

/// The files of a run, by index, whose output this process writes (`--file-group`).
pub struct Group {
    members: Vec<usize>,
    parent: &'static Parent,
}

impl Group {
    /// Makes the run of `config` compile only the files of `group` among `sources`, the run's Scala
    /// files, its names agreed with the other groups' processes; takes stdin for their answers. Leaves
    /// the run to one process if the macros see retained trees, which hold left-out bodies.
    pub fn join(
        group: FileGroup,
        sources: &[SourceFile],
        (config, macros): (&mut Config, &macros::Settings),
    ) -> Result<Group, String> {
        let parent: &'static Parent = Box::leak(Box::new(Parent::take_stdin()?));
        if macros.retain_trees {
            leave_run(parent);
        }
        config.file_group = Some(group);
        let exchange = Box::new(|told: &str| parent.exchange_names(told));
        config.names_exchange = Some(NamesExchange(Box::leak(exchange)));
        let members = group.members(sources.iter().map(|s| s.text.as_str()));
        Ok(Group { members, parent })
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

    /// Ends this process if `compiled` is refused as a file is suspended: the process that started
    /// it then compiles all files itself.
    pub fn leave_suspended<T>(&self, compiled: &Result<T, Refusal>) {
        if compiled.as_ref().is_err_and(is_suspension) {
            leave_run(self.parent);
        }
    }

    /// Tells the process that started this one whether the group's files are `accepted`, the
    /// Java enums `sealed` they seal and the warnings that the summaries among `warnings` count; if
    /// all groups' files are accepted, returns the enums of all and makes the summaries count the
    /// warnings of all, one that several groups met as often as one of them did. `None` if not, or
    /// when that process is gone.
    pub fn agree(
        &self,
        accepted: bool,
        sealed: &BTreeSet<String>,
        warnings: &mut Diagnostics,
    ) -> Option<BTreeSet<String>> {
        let mut told: Vec<String> = sealed.iter().cloned().collect();
        for Counted { option, warnings } in warnings.items.iter().filter_map(|d| d.counted.as_ref()) {
            told.extend(warnings.iter().map(|(hash, n)| format!("{option}={hash:x}={n}")));
        }
        let line = if accepted { format!("{ACCEPTED} {}", told.join(" ")) } else { REFUSED.to_owned() };

        let answer = self.parent.ask(&line)?;
        let (counts, sealed): (Vec<&str>, Vec<&str>) =
            answer.strip_prefix(ACCEPTED)?.split_whitespace().partition(|word| word.contains('='));
        for d in &mut warnings.items {
            let Some(Counted { option, .. }) = d.counted else { continue };
            d.message = summary_text(option, number_told(option, &counts));
        }
        Some(sealed.into_iter().map(str::to_owned).collect())
    }

    /// Runs `agree` for `sealed`, the Java enums each run of this process seals, the first run with
    /// the other groups' files, and marks in `classes`, the group's, those the other groups seal, as
    /// one run of all files does, with the summaries among `warnings`; determines whether all files
    /// are accepted.
    pub fn agree_on_classes(
        &self,
        accepted: bool,
        sealed: &[BTreeSet<String>],
        classes: &mut [ClassBytes],
        warnings: &mut Diagnostics,
    ) -> Result<bool, String> {
        let own = sealed.first().cloned().unwrap_or_default();
        let Some(all) = self.agree(accepted, &own, warnings) else { return Ok(false) };
        let others: BTreeSet<String> = all.difference(&own).cloned().collect();
        if sealed.len() == 1 && !others.is_empty() {
            classes.iter_mut().try_for_each(|c| classfile::seal_enums(&mut c.bytes, &others))?;
        }
        Ok(true)
    }
}

/// Tells the process that started this one, `parent`, to compile all files itself, and ends.
fn leave_run(parent: &Parent) -> ! {
    parent.ask(ALONE);
    std::process::exit(1)
}

/// Adds up the warnings of `option` in `told`, the words `OPTION=HASH=N` of all groups, the largest
/// `N` for each hash.
fn number_told(option: &str, told: &[&str]) -> usize {
    let mut most: HashMap<&str, usize> = HashMap::new();
    let of_option = told.iter().filter_map(|word| word.strip_prefix(option)?.strip_prefix('='));
    for (hash, n) in of_option.filter_map(|word| word.split_once('=')) {
        let most = most.entry(hash).or_default();
        *most = n.parse().unwrap_or(0).max(*most);
    }
    most.values().sum()
}

#[cfg(test)]
mod tests {
    use super::number_told;

    #[test]
    fn counts_a_warning_of_several_groups_as_often_as_one_met_it() {
        let told = ["-feature=a=1", "-feature=a=2", "-feature=b=1", "-deprecation=a=4"];
        assert_eq!((number_told("-feature", &told), number_told("-deprecation", &told)), (3, 4));
    }
}
