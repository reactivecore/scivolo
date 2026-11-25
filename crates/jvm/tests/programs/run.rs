//! Runs the compiled programs from one JVM through the runner and reads what each printed.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

/// Begins the line the runner prints after a program's output (`Runner.Mark`).
const MARK: &str = "\u{1}program-end ";

/// The class of the runner.
const RUNNER: &str = "scivolo.programs.Runner";

/// What a program printed and how its `main` ended: `ok` or the exception.
pub struct Ended {
    pub output: String,
    pub status: String,
}

/// Runs the runner over `classpath` on `java -Xverify:all` in the en-US locale with the classes
/// `mains`; returns how each main that ran ended, by class, and the JVM's standard error.
pub fn run(classpath: &[PathBuf], mains: &[String]) -> (BTreeMap<String, Ended>, String) {
    let classpath: Vec<String> = classpath.iter().map(|p| p.display().to_string()).collect();
    let run = Command::new("java")
        .args(["-Xverify:all", "-Duser.language=en", "-Duser.country=US"])
        .args(["-cp", &classpath.join(":"), RUNNER])
        .args(mains)
        .output()
        .expect("running java");

    let stdout = String::from_utf8_lossy(&run.stdout);
    let mut ended = BTreeMap::new();
    let mut rest = &stdout[..];
    while let Some(at) = rest.find(MARK) {
        let output = rest[..at].to_owned();
        let (line, tail) = rest[at + MARK.len()..].split_once('\n').unwrap_or((&rest[at + MARK.len()..], ""));
        let (name, status) = line.split_once(' ').unwrap_or((line, ""));
        ended.insert(name.to_owned(), Ended { output, status: status.to_owned() });
        rest = tail;
    }
    (ended, String::from_utf8_lossy(&run.stderr).into_owned())
}
