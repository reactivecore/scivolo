use std::collections::BTreeMap;

/// Begins the line a runner prints after a program's output, followed by the program and how its
/// `main` ended: `ok` or the exception (`Runner.Mark` in the runners).
pub const MARK: &str = "\u{1}program-end ";

/// The status of a program whose `main` returned.
const OK: &str = "ok";

/// What a program printed and how its `main` ended: `ok` or the exception.
pub struct Ended {
    pub output: String,
    pub status: String,
}

/// Reads what each program printed from the standard output of a runner, by the name the runner
/// printed after it.
pub fn read_ended(stdout: &str) -> BTreeMap<String, Ended> {
    let mut ended = BTreeMap::new();
    let mut rest = stdout;
    while let Some(at) = rest.find(MARK) {
        let output = rest[..at].to_owned();
        let after = &rest[at + MARK.len()..];
        let (line, tail) = after.split_once('\n').unwrap_or((after, ""));
        let (name, status) = line.split_once(' ').unwrap_or((line, ""));
        ended.insert(name.to_owned(), Ended { output, status: status.to_owned() });
        rest = tail;
    }
    ended
}

/// Compares how a program ended with its `expected` output; returns why it fails, if it does:
/// it did not run (the runner's standard error `stderr` tells why), threw, or printed otherwise.
pub fn compare(ended: Option<&Ended>, expected: &str, stderr: &str) -> Option<String> {
    let Some(ended) = ended else {
        return Some(format!("did not run; the runner's standard error:\n{stderr}"));
    };
    if ended.status != OK {
        return Some(format!("threw {} after printing:\n{}", ended.status, ended.output));
    }
    (ended.output != expected).then(|| format!("printed\n{}\ninstead of\n{expected}", ended.output))
}
