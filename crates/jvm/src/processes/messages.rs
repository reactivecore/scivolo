//! The messages of a group's process on stderr, as records the process that started it merges.

use super::Group;
use lower::driver::{Place, Shown};
use std::collections::{HashMap, HashSet};
use std::io::Write;

/// The `Place::section` of a refusal.
const REFUSAL: usize = 0;

/// The start of the header of a message of a group's process, followed by its place and the
/// length of its text, which follow on the next line; it starts with a control character, which
/// no program output is mistaken for, and it may follow other output on its line.
const MESSAGE: &str = "\u{1}scivolo: message ";

/// The `Place::pass` of a refusal of a file outside the group of the process reporting it.
const OTHER_GROUP: usize = 1;

/// Prints messages `shown` to stderr: as they are without `group`, else each as a record, a
/// refusal of a file outside the group marked `OTHER_GROUP`.
pub fn print(shown: &[Shown], group: Option<&Group>) {
    let mut err = std::io::stderr().lock();
    for s in shown {
        let Place { section, phase, mut pass, file } = s.place;
        let Some(group) = group else {
            let _ = writeln!(err, "{}", s.text);
            continue;
        };
        if section == REFUSAL && !group.contains(file) {
            pass = OTHER_GROUP;
        }
        let _ = write!(err, "{MESSAGE}{section} {phase} {pass} {file} {}\n{}", s.text.len(), s.text);
    }
}

/// What a group's process printed to stderr: its messages, and the rest.
#[derive(Default)]
pub struct Printed {
    pub other: Vec<u8>,
    pub messages: Vec<Shown>,
}

/// Reads the records of messages out of `stderr` of a group's process.
pub fn parse(stderr: &[u8]) -> Printed {
    let mut printed = Printed::default();
    let mut rest = stderr;
    while !rest.is_empty() {
        let end = rest.iter().position(|&b| b == b'\n').map_or(rest.len(), |i| i + 1);
        let (line, after) = rest.split_at(end);
        rest = after;
        let at = line.windows(MESSAGE.len()).position(|w| w == MESSAGE.as_bytes());
        let Some(at) = at else {
            printed.other.extend_from_slice(line);
            continue;
        };
        printed.other.extend_from_slice(&line[..at]);
        let header = String::from_utf8_lossy(&line[at + MESSAGE.len()..]);
        let numbers: Vec<usize> = header.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        let &[section, phase, pass, file, len] = numbers.as_slice() else { continue };
        let (text, after) = rest.split_at(len.min(rest.len()));
        rest = after;
        let place = Place { section, phase, pass, file };
        printed.messages.push(Shown { place, text: String::from_utf8_lossy(text).into_owned() });
    }
    printed
}

/// Prints `printed`, the stderr of the processes of a run in group order: what each printed but
/// its messages, left out where an earlier process printed the same, then `merged` messages.
pub fn merge(printed: Vec<Printed>) {
    let mut err = std::io::stderr().lock();
    let mut others = HashSet::new();
    let mut messages = Vec::new();
    for p in printed {
        if others.insert(p.other.clone()) {
            let _ = err.write_all(&p.other);
        }
        messages.push(p.messages);
    }
    merged(messages).iter().for_each(|m| _ = writeln!(err, "{}", m.text));
}

/// Determines the messages of the processes of a run, `messages` in group order, by their places:
/// each text as often as one process reports it, a refusal of a file from another group left out
/// where the file's group refuses it.
fn merged(messages: Vec<Vec<Shown>>) -> Vec<Shown> {
    let mut times: HashMap<String, usize> = HashMap::new();
    for of_process in &messages {
        let mut counted: HashMap<&str, usize> = HashMap::new();
        of_process.iter().for_each(|m| *counted.entry(&m.text).or_default() += 1);
        for (text, n) in counted {
            let most = times.entry(text.to_owned()).or_default();
            *most = n.max(*most);
        }
    }

    let mut all: Vec<Shown> = messages.into_iter().flatten().collect();
    all.sort_by_key(|m| m.place);
    let owned = |m: &Shown| m.place.section == REFUSAL && m.place.pass != OTHER_GROUP;
    let refused: HashSet<usize> = all.iter().filter(|m| owned(m)).map(|m| m.place.file).collect();
    all.retain(|m| m.place.section != REFUSAL || owned(m) || !refused.contains(&m.place.file));
    all.retain(|m| match times.get_mut(&m.text) {
        Some(left) if *left > 0 => {
            *left -= 1;
            true
        }
        _ => false,
    });
    all
}

#[cfg(test)]
mod tests {
    use super::{MESSAGE, OTHER_GROUP, merged, parse};
    use lower::driver::{Place, Shown};

    #[test]
    fn merges_by_place_a_text_as_often_as_one_process_reports_it() {
        let shown = |section, pass, file, text: &str| Shown {
            place: Place { section, phase: 0, pass, file },
            text: text.into(),
        };
        let first = vec![shown(1, 5, 1, "w"), shown(1, 5, 1, "w"), shown(0, OTHER_GROUP, 0, "partial")];
        let second = vec![shown(1, 5, 1, "w"), shown(0, 0, 0, "whole"), shown(0, OTHER_GROUP, 2, "only")];
        let texts: Vec<String> = merged(vec![first, second]).into_iter().map(|m| m.text).collect();
        assert_eq!(texts, ["whole", "only", "w", "w"]);
    }

    #[test]
    fn reads_messages_of_several_lines_between_other_output() {
        let stderr = format!("macro\nunended{MESSAGE}1 0 3 2 10\nwarning:\nx{MESSAGE}2 0 0 0 5\nfatalend");
        let printed = parse(stderr.as_bytes());
        assert_eq!(printed.other, b"macro\nunendedend");
        let texts: Vec<&str> = printed.messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, ["warning:\nx", "fatal"]);
        assert_eq!((printed.messages[0].place.pass, printed.messages[0].place.file), (3, 2));
    }
}
