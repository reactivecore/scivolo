//! Runs the compiled programs from one JVM through the runner.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use testprograms::Ended;

/// The class of the JVM's runner (JvmRunner.scala).
const RUNNER: &str = "scivolo.programs.JvmRunner";

/// Runs the runner over `classpath` on `java -Xverify:all` in the en-US locale with the arguments
/// `args`; returns how each program that ran ended, by its argument, and the JVM's standard error.
pub fn run(classpath: &[PathBuf], args: &[String]) -> (BTreeMap<String, Ended>, String) {
    let classpath: Vec<String> = classpath.iter().map(|p| p.display().to_string()).collect();
    let run = Command::new("java")
        .args(["-Xverify:all", "-Duser.language=en", "-Duser.country=US"])
        .args(["-cp", &classpath.join(":"), RUNNER])
        .args(args)
        .output()
        .expect("running java");
    let ended = testprograms::read_ended(&String::from_utf8_lossy(&run.stdout));
    (ended, String::from_utf8_lossy(&run.stderr).into_owned())
}
