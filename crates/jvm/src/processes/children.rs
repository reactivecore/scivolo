//! The process that starts the processes of a run and merges what they report.

use super::group::REFUSED;
use super::messages;
use super::talk::{Talk, Verdict, answer, forward, outcome};
use std::collections::HashSet;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;

/// The options a group's process gets in place of the run's: the libraries from Maven become
/// the `--cp` entries of their fetched jars.
const LEFT_OUT: [&str; 4] = ["--processes", "--report", "--dep", "--repository"];

/// The option that names a process's group.
const FILE_GROUP: &str = "--file-group";

/// The tag of a problem record, which several groups may report alike.
const PROBLEM: &str = "problem\t";

/// A started process of one group, and the threads that forward its stdout, determining whether it
/// told its verdict, and collect its stderr.
struct Started {
    child: Child,
    stdout: JoinHandle<bool>,
    stderr: JoinHandle<Vec<u8>>,
}

/// Compiles the run in `count` processes of this program, each given the command line of this
/// one with `--file-group K/COUNT`, the jars `fetched` from Maven as `--cp` in place of `--dep`
/// and `--repository`, and, if the run has the report `report`, a report of its own;
/// when all groups' files are accepted each writes its output, else none does. Forwards the
/// processes' stdout, prints their stderr as `messages::merge` does, and merges their reports
/// into `report`, a problem an earlier one reported left out. Ends this process with
/// the run's status; returns if it has to compile all files itself, of which nothing is written or
/// printed on stderr yet.
pub fn fan_out(count: u16, report: Option<&Path>, fetched: &[PathBuf]) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| format!("finding this program: {e}"))?;
    let args = passed_on(std::env::args_os().skip(1).collect());
    let (mut started, mut talks): (Vec<Started>, Vec<Talk>) = Default::default();
    for index in 0..count {
        let mut command = Command::new(&program);
        command.arg(format!("{FILE_GROUP}={index}/{count}"));
        if let Some(report) = report {
            command.arg("--report").arg(part(report, index));
        }
        command.args(fetched.iter().flat_map(|jar| ["--cp".as_ref(), jar.as_os_str()]));
        command.args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        match start(&mut command) {
            Ok((s, talk)) => {
                started.push(s);
                talks.push(talk);
            }
            Err(e) => {
                end(started);
                return Err(e);
            }
        }
    }

    let line = match outcome(&mut talks) {
        Verdict::Accepted(line) => Some(line),
        Verdict::Refused => None,
        Verdict::Alone => {
            end(started);
            return Ok(());
        }
    };
    talks.iter_mut().for_each(|talk| answer(talk, line.as_deref().unwrap_or(REFUSED)));
    drop(talks);
    let failed = finish(started)?;
    if let Some(report) = report {
        merge(report, count)?;
    }
    std::process::exit(i32::from(failed || line.is_none()))
}

/// Ends the `started` processes and waits until their stdout is forwarded.
fn end(started: Vec<Started>) {
    for mut s in started {
        let _ = s.child.kill();
        let _ = s.child.wait();
        let _ = s.stdout.join();
    }
}

/// Determines the number of processes of a run of `scala_files` Scala files for which `asked`
/// processes are asked: at most one per file, `None` for one process.
pub fn count(asked: Option<u16>, scala_files: usize) -> Option<u16> {
    let count = asked?.min(u16::try_from(scala_files).unwrap_or(u16::MAX));
    (count > 1).then_some(count)
}

/// Starts `command`, forwarding its stdout and collecting its stderr on threads.
fn start(command: &mut Command) -> Result<(Started, Talk), String> {
    let mut child = command.spawn().map_err(|e| format!("starting a group: {e}"))?;
    let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (Some(stdin), Some(stdout), Some(mut stderr)) = pipes else {
        return Err("starting a group: no pipes".to_owned());
    };
    let (tell, told) = channel();
    let stdout = std::thread::spawn(move || forward(stdout, &mut std::io::stdout(), tell));
    let stderr = std::thread::spawn(move || {
        let mut all = Vec::new();
        stderr.read_to_end(&mut all).ok();
        all
    });
    Ok((Started { child, stdout, stderr }, Talk { stdin, told }))
}

/// Waits for the `started` processes and prints their stderr, then a line for each that ended
/// without saying why; determines whether one fails.
fn finish(started: Vec<Started>) -> Result<bool, String> {
    let count = started.len();
    let mut failed = false;
    let (mut printed, mut died) = (Vec::new(), Vec::new());
    for (index, mut s) in started.into_iter().enumerate() {
        let status = s.child.wait().map_err(|e| format!("running a group: {e}"))?;
        failed |= !status.success();
        let told = s.stdout.join().unwrap_or_default();
        let stderr = s.stderr.join().unwrap_or_default();
        if is_unexplained(status, told, &stderr) {
            died.push(format!("the process of file group {index}/{count} ended unexpectedly: {status}"));
        }
        printed.push(messages::parse(&stderr));
    }
    messages::merge(printed);
    died.iter().for_each(|line| eprintln!("{line}"));
    Ok(failed)
}

/// Whether a group's process that ended with `status` does not say why on `stderr`: a signal ended
/// it, or a macro did before it `told` its verdict.
fn is_unexplained(status: ExitStatus, told: bool, stderr: &[u8]) -> bool {
    match status.code() {
        None => true,
        Some(1) => !told && stderr.is_empty(),
        Some(_) => !told,
    }
}

/// Leaves out of `args` the options of `LEFT_OUT`, written as `--option VALUE` or `--option=VALUE`.
fn passed_on(args: Vec<OsString>) -> Vec<OsString> {
    let mut kept = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        if LEFT_OUT.contains(&text.as_ref()) {
            args.next();
        } else if !LEFT_OUT.iter().any(|o| text.starts_with(&format!("{o}="))) {
            kept.push(arg);
        }
    }
    kept
}

/// The report of group `index` of this process's run with report `report`.
fn part(report: &Path, index: u16) -> PathBuf {
    let mut name = report.as_os_str().to_owned();
    name.push(format!(".{}.{index}", std::process::id()));
    PathBuf::from(name)
}

/// Writes to `report` the records of the reports of the `count` groups, in order, a problem
/// record an earlier group reported left out, and removes those reports.
fn merge(report: &Path, count: u16) -> Result<(), String> {
    let mut out = String::new();
    let mut problems = HashSet::new();
    for index in 0..count {
        let path = part(report, index);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for line in text.lines() {
            if !line.starts_with(PROBLEM) || problems.insert(line.to_owned()) {
                out.push_str(line);
                out.push('\n');
            }
        }
        let _ = std::fs::remove_file(&path);
    }
    std::fs::write(report, out).map_err(|e| format!("writing {}: {e}", report.display()))
}

#[cfg(test)]
mod tests {
    use super::passed_on;
    use std::ffi::OsString;

    #[test]
    fn passes_on_all_but_the_processes_the_report_and_the_libraries() {
        let args = ["--processes", "4", "--report=r", "-d", "out", "--report", "r", "A.scala"];
        let args = args.into_iter().chain(["--dep", "a::b:1", "--repository=r", "--repository", "s"]);
        let kept = passed_on(args.map(OsString::from).collect());
        assert_eq!(kept, ["-d", "out", "A.scala"]);
    }
}
