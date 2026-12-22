//! The process that starts the processes of a run and merges what they report.

use super::group::{ACCEPTED, REFUSED};
use super::messages;
use std::collections::HashSet;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

/// The options a group's process gets in place of the run's: the libraries from Maven become
/// the `--cp` entries of their fetched jars.
const LEFT_OUT: [&str; 4] = ["--processes", "--report", "--dep", "--repository"];

/// The option that names a process's group.
const FILE_GROUP: &str = "--file-group";

/// The tag of a problem record, which several groups may report alike.
const PROBLEM: &str = "problem\t";

/// A started process of one group, whether it tells that its files are accepted, and the threads
/// that forward its stdout and collect its stderr.
struct Started {
    child: Child,
    verdict: Receiver<bool>,
    stdout: JoinHandle<()>,
    stderr: JoinHandle<Vec<u8>>,
}

/// Compiles the run in `count` processes of this program, each given the command line of this
/// one with `--file-group K/COUNT`, the jars `fetched` from Maven as `--cp` in place of `--dep`
/// and `--repository`, and, if the run has the report `report`, a report of its own;
/// when all groups' files are accepted each writes its output, else none does. Forwards the
/// processes' stdout, prints their stderr as `messages::merge` does, and merges their reports
/// into `report`, a problem an earlier one reported left out. Determines whether the run fails.
pub fn fan_out(count: u16, report: Option<&Path>, fetched: &[PathBuf]) -> Result<bool, String> {
    let program = std::env::current_exe().map_err(|e| format!("finding this program: {e}"))?;
    let args = passed_on(std::env::args_os().skip(1).collect());
    let mut started: Vec<Started> = Vec::new();
    for index in 0..count {
        let mut command = Command::new(&program);
        command.arg(format!("{FILE_GROUP}={index}/{count}"));
        if let Some(report) = report {
            command.arg("--report").arg(part(report, index));
        }
        command.args(fetched.iter().flat_map(|jar| ["--cp".as_ref(), jar.as_os_str()]));
        command.args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        match start(&mut command) {
            Ok(s) => started.push(s),
            Err(e) => {
                for s in &mut started {
                    let _ = s.child.kill();
                    let _ = s.child.wait();
                }
                return Err(e);
            }
        }
    }

    let accepted = started.iter().all(|s| s.verdict.recv().unwrap_or(false));
    let failed = finish(started, accepted)?;
    if let Some(report) = report {
        merge(report, count)?;
    }
    Ok(failed || !accepted)
}

/// Determines the number of processes of a run of `scala_files` Scala files for which `asked`
/// processes are asked: at most one per file, `None` for one process.
pub fn count(asked: Option<u16>, scala_files: usize) -> Option<u16> {
    let count = asked?.min(u16::try_from(scala_files).unwrap_or(u16::MAX));
    (count > 1).then_some(count)
}

/// Starts `command`, forwarding its stdout and collecting its stderr on threads.
fn start(command: &mut Command) -> Result<Started, String> {
    let mut child = command.spawn().map_err(|e| format!("starting a group: {e}"))?;
    let (Some(stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
        return Err("starting a group: no pipes".to_owned());
    };
    let (told, verdict) = channel();
    let stdout = std::thread::spawn(move || forward(stdout, &mut std::io::stdout(), told));
    let stderr = std::thread::spawn(move || {
        let mut all = Vec::new();
        stderr.read_to_end(&mut all).ok();
        all
    });
    Ok(Started { child, verdict, stdout, stderr })
}

/// Forwards `stdout` of a group's process to `out` byte for byte, but for the line that tells
/// whether its files are accepted, which goes to `told`.
fn forward(stdout: impl Read, out: &mut impl Write, told: Sender<bool>) {
    let mut told = Some(told);
    let mut reader = BufReader::new(stdout);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        let verdict = told.as_ref().and_then(|_| verdict_of(line.strip_suffix(b"\n").unwrap_or(&line)));
        match (verdict, told.take()) {
            (Some((end, accepted)), Some(told)) => {
                let _ = out.write_all(&line[..end]);
                let _ = told.send(accepted);
            }
            (_, kept) => {
                told = kept;
                let _ = out.write_all(&line);
            }
        }
        let _ = out.flush();
        line.clear();
    }
}

/// Where in `line` the verdict of a group's process starts and whether it accepts, if the line
/// ends with one.
fn verdict_of(line: &[u8]) -> Option<(usize, bool)> {
    let mut verdicts = [(ACCEPTED, true), (REFUSED, false)].into_iter();
    verdicts.find(|(v, _)| line.ends_with(v.as_bytes())).map(|(v, accepted)| (line.len() - v.len(), accepted))
}

/// Answers the `started` processes whether all groups' files are `accepted`, waits for them and
/// prints their stderr; determines whether one fails.
fn finish(mut started: Vec<Started>, accepted: bool) -> Result<bool, String> {
    let answer = if accepted { ACCEPTED } else { REFUSED };
    for stdin in started.iter_mut().filter_map(|s| s.child.stdin.take()) {
        let _ = writeln!(&stdin, "{answer}");
    }
    let mut failed = false;
    let mut printed = Vec::new();
    for mut s in started {
        failed |= !s.child.wait().map_err(|e| format!("running a group: {e}"))?.success();
        let _ = s.stdout.join();
        printed.push(messages::parse(&s.stderr.join().unwrap_or_default()));
    }
    messages::merge(printed);
    Ok(failed)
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
    use super::{forward, passed_on, verdict_of};
    use crate::processes::group::{ACCEPTED, REFUSED};
    use std::ffi::OsString;

    #[test]
    fn forwards_the_output_of_a_group_byte_for_byte() {
        let (told, verdict) = std::sync::mpsc::channel();
        let stdout = format!("a\nmacro{ACCEPTED}\nb\nunterminated");
        let mut out = Vec::new();
        forward(stdout.as_bytes(), &mut out, told);
        assert_eq!(String::from_utf8_lossy(&out), "a\nmacrob\nunterminated");
        assert_eq!(verdict.recv(), Ok(true));
    }

    #[test]
    fn passes_on_all_but_the_processes_the_report_and_the_libraries() {
        let args = ["--processes", "4", "--report=r", "-d", "out", "--report", "r", "A.scala"];
        let args = args.into_iter().chain(["--dep", "a::b:1", "--repository=r", "--repository", "s"]);
        let kept = passed_on(args.map(OsString::from).collect());
        assert_eq!(kept, ["-d", "out", "A.scala"]);
    }

    #[test]
    fn finds_the_verdict_after_output_without_a_line_feed() {
        assert_eq!(verdict_of(format!("macro says hi{ACCEPTED}").as_bytes()), Some((13, true)));
        assert_eq!(verdict_of(REFUSED.as_bytes()), Some((0, false)));
        assert_eq!(verdict_of(b"accepted"), None);
    }
}
