//! What the process that starts a run's processes and these tell each other: the names their files
//! met, and whether their files are accepted with the Java enums they seal.

use super::group::{ACCEPTED, ALONE, NAMES, REFUSED};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::ChildStdin;
use std::sync::mpsc::{Receiver, Sender};

/// What a group's process tells: the names its files met, or its verdict.
#[derive(Debug, PartialEq)]
pub enum Told {
    Names(String),
    Verdict(Verdict),
}

/// What becomes of the files of a group, or of all.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    /// Accepted, with the Java enums they seal; of all files, the line that tells so.
    Accepted(String),
    Refused,
    /// One process has to compile all files.
    Alone,
}

/// The two ends of the talk with a group's process: its stdin and what it tells on its stdout.
pub struct Talk {
    pub stdin: ChildStdin,
    pub told: Receiver<Told>,
}

/// Lets the processes of `talks` agree on their names and waits for the verdicts of all, or for the
/// first `Verdict::Alone`; if all accept their files, makes the line that tells each so, with the
/// Java enums all seal.
pub fn outcome(talks: &mut [Talk]) -> Verdict {
    let mut verdicts = share_names(talks);
    let mut sealed = Some(String::new());
    for (told, talk) in verdicts.iter_mut().zip(talks) {
        match told.take().unwrap_or_else(|| verdict(talk)) {
            Verdict::Accepted(enums) => sealed = sealed.map(|all| all + " " + &enums),
            Verdict::Refused => sealed = None,
            Verdict::Alone => return Verdict::Alone,
        }
    }
    let Some(sealed) = sealed else { return Verdict::Refused };
    let sealed: BTreeSet<&str> = sealed.split_whitespace().collect();
    Verdict::Accepted(format!("{ACCEPTED} {}", sealed.into_iter().collect::<Vec<_>>().join(" ")))
}

/// Answers the names each process of `talks` tells with those of all, or with none once some
/// process tells none; returns the verdict of each process that told it already.
fn share_names(talks: &mut [Talk]) -> Vec<Option<Verdict>> {
    let told: Vec<Option<Told>> = talks.iter().map(|t| t.told.recv().ok()).collect();
    let names = told.iter().map(|t| match t {
        Some(Told::Names(names)) => Some(names.as_str()),
        _ => None,
    });
    let line = names.collect::<Option<Vec<&str>>>().map_or(REFUSED.to_owned(), |n| merged_names(&n));
    let answered = talks.iter_mut().zip(told).map(|(talk, t)| match t {
        Some(Told::Names(_)) => {
            answer(talk, &line);
            None
        }
        Some(Told::Verdict(verdict)) => Some(verdict),
        None => Some(Verdict::Refused),
    });
    answered.collect()
}

/// Joins the `names` of all groups, `SLOT:…` words, in the order of their slots, into the answer.
fn merged_names(names: &[&str]) -> String {
    let mut words: Vec<&str> = names.iter().flat_map(|n| n.split_whitespace()).collect();
    words.sort_by_key(|w| w.split(':').next().and_then(|slot| slot.parse::<usize>().ok()));
    format!("{NAMES} {}", words.join(" "))
}

/// Waits for the verdict of `talk`'s process, answering names it tells again, after a refusal, with none.
fn verdict(talk: &mut Talk) -> Verdict {
    loop {
        match talk.told.recv() {
            Ok(Told::Names(_)) => answer(talk, REFUSED),
            Ok(Told::Verdict(verdict)) => return verdict,
            Err(_) => return Verdict::Refused,
        }
    }
}

/// Writes `line` to the stdin of `talk`'s process.
pub fn answer(talk: &mut Talk, line: &str) {
    let _ = writeln!(talk.stdin, "{line}");
}

/// Forwards `stdout` of a group's process to `out` byte for byte, but for the lines that
/// tell its names and at last whether its files are accepted, which go to `tell`;
/// determines whether it told the latter.
pub fn forward(stdout: impl Read, out: &mut impl Write, tell: Sender<Told>) -> bool {
    let mut tell = Some(tell);
    let mut reader = BufReader::new(stdout);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        let told = tell.as_ref().and_then(|_| told_in(line.strip_suffix(b"\n").unwrap_or(&line)));
        match (told, tell.take()) {
            (Some((end, told)), Some(sender)) => {
                let _ = out.write_all(&line[..end]);
                let last = matches!(told, Told::Verdict(_));
                let _ = sender.send(told);
                tell = (!last).then_some(sender);
            }
            (_, kept) => {
                tell = kept;
                let _ = out.write_all(&line);
            }
        }
        let _ = out.flush();
        line.clear();
    }
    tell.is_none()
}

/// Finds in `line` where what a group's process tells starts, and that, if the line ends with it.
fn told_in(line: &[u8]) -> Option<(usize, Told)> {
    if line.ends_with(REFUSED.as_bytes()) {
        return Some((line.len() - REFUSED.len(), Told::Verdict(Verdict::Refused)));
    }
    if line.ends_with(ALONE.as_bytes()) {
        return Some((line.len() - ALONE.len(), Told::Verdict(Verdict::Alone)));
    }
    let after = |tag: &str| {
        let start = line.windows(tag.len()).rposition(|w| w == tag.as_bytes())?;
        Some((start, std::str::from_utf8(&line[start + tag.len()..]).ok()?.to_owned()))
    };
    let verdict = after(ACCEPTED).map(|(start, sealed)| (start, Told::Verdict(Verdict::Accepted(sealed))));
    verdict.or_else(|| after(NAMES).map(|(start, names)| (start, Told::Names(names))))
}

#[cfg(test)]
mod tests {
    use super::{Told, Verdict, forward, merged_names, told_in};
    use crate::processes::group::{ACCEPTED, NAMES, REFUSED};

    #[test]
    fn forwards_the_output_of_a_group_byte_for_byte() {
        let (tell, told) = std::sync::mpsc::channel();
        let stdout = format!("a\nb{NAMES} 0:0:1\nmacro{ACCEPTED} E\nb\nunterminated");
        let mut out = Vec::new();
        assert!(forward(stdout.as_bytes(), &mut out, tell));
        assert_eq!(String::from_utf8_lossy(&out), "a\nbmacrob\nunterminated");
        assert_eq!(told.recv(), Ok(Told::Names(" 0:0:1".to_owned())));
        assert_eq!(told.recv(), Ok(Told::Verdict(Verdict::Accepted(" E".to_owned()))));
    }

    #[test]
    fn orders_names_by_the_file_typed_when_they_were_met() {
        let merged = merged_names(&[" 0:0:2 10:1:1", " 2:0:1 2:1:7.1"]);
        assert_eq!(merged, format!("{NAMES} 0:0:2 2:0:1 2:1:7.1 10:1:1"));
    }

    #[test]
    fn finds_the_verdict_after_output_without_a_line_feed() {
        let accepted = told_in(format!("macro says hi{ACCEPTED}").as_bytes());
        assert_eq!(accepted, Some((13, Told::Verdict(Verdict::Accepted(String::new())))));
        assert_eq!(told_in(REFUSED.as_bytes()), Some((0, Told::Verdict(Verdict::Refused))));
        assert_eq!(told_in(b"accepted"), None);
    }
}
