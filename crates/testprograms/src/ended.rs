use std::collections::BTreeMap;

/// Begins the line a runner prints before it runs a program, followed by the program
/// (`Runner.Start` in the runners).
const START: &str = "\u{1}program-start ";

/// Begins the line a runner prints after a program's output, followed by the program and how its
/// `main` ended: `ok` or the exception (`Runner.Mark` in the runners).
const MARK: &str = "\u{1}program-end ";

/// The status of a program whose `main` returned.
const OK: &str = "ok";

/// The status of a program that started but did not end: it exited, crashed or ran out of time.
const STOPPED: &str = "";

/// What a program printed and how its `main` ended: `ok`, the exception, or nothing when it
/// stopped the runner.
pub struct Ended {
    pub output: String,
    pub status: String,
}

/// Reads what each program printed from the standard output of a runner, by the name the runner
/// printed before it.
pub fn read_ended(stdout: &str) -> BTreeMap<String, Ended> {
    let mut ended = BTreeMap::new();
    for run in stdout.split(START).skip(1) {
        let (name, rest) = run.split_once('\n').unwrap_or((run, ""));
        let (output, status) = match rest.split_once(MARK) {
            Some((output, end)) => {
                let line = end.lines().next().unwrap_or_default();
                (output, line.strip_prefix(name).and_then(|s| s.strip_prefix(' ')).unwrap_or(line))
            }
            None => (rest, STOPPED),
        };
        ended.insert(name.to_owned(), Ended { output: output.to_owned(), status: status.to_owned() });
    }
    ended
}

/// Runs the programs `names` in their order through `run`, which runs a runner over the programs
/// it is given and returns its standard output and error, again over the programs after one that
/// stops the runner; returns how each program that ran ended, by its name, and the standard errors.
pub fn run_all(
    names: &[String],
    run: impl Fn(&[String]) -> (String, String),
) -> (BTreeMap<String, Ended>, String) {
    let (mut ended, mut stderr) = (BTreeMap::new(), String::new());
    let mut rest = names;
    while !rest.is_empty() {
        let (stdout, errors) = run(rest);
        stderr.push_str(&errors);
        ended.extend(read_ended(&stdout));
        let stopped = rest.iter().position(|n| ended.get(n).is_none_or(|e: &Ended| e.status == STOPPED));
        let Some(at) = stopped.filter(|&at| ended.contains_key(&rest[at])) else { break };
        rest = &rest[at + 1..];
    }
    (ended, stderr)
}

/// Compares how a program ended with its `expected` output; returns why it fails, if it does:
/// it did not run or stopped the runner (the runner's standard error `stderr` tells why), threw,
/// or printed otherwise.
pub fn compare(ended: Option<&Ended>, expected: &str, stderr: &str) -> Option<String> {
    let Some(ended) = ended else {
        return Some(format!("did not run; the runner's standard error:\n{stderr}"));
    };
    match ended.status.as_str() {
        OK => {
            (ended.output != expected).then(|| format!("printed\n{}\ninstead of\n{expected}", ended.output))
        }
        STOPPED => Some(format!(
            "stopped the runner (exited, crashed or ran out of time) after printing:\n{}\nthe runner's \
             standard error:\n{stderr}",
            ended.output
        )),
        thrown => Some(format!("threw {thrown} after printing:\n{}", ended.output)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_starts_but_does_not_end_stopped_the_runner() {
        let stdout = format!("{START}a b=dir\nhi\n{MARK}a b=dir ok\n{START}c\npartial");
        let ended = read_ended(&stdout);
        assert_eq!(compare(ended.get("a b=dir"), "hi\n", ""), None);
        assert!(compare(ended.get("c"), "", "").is_some_and(|why| why.starts_with("stopped the runner")));
        assert!(compare(ended.get("d"), "", "").is_some_and(|why| why.starts_with("did not run")));
    }

    #[test]
    fn the_programs_after_one_that_stops_the_runner_run_again() {
        let names: Vec<String> = ["a", "b", "c"].map(str::to_owned).into();
        let runner = |names: &[String]| {
            let mut printed = String::new();
            for n in names {
                printed.push_str(&format!("{START}{n}\n"));
                if n == "b" {
                    break;
                }
                printed.push_str(&format!("{MARK}{n} ok\n"));
            }
            (printed, String::new())
        };
        let (ended, _) = run_all(&names, runner);
        assert!(compare(ended.get("a"), "", "").is_none());
        assert!(compare(ended.get("b"), "", "").is_some_and(|why| why.starts_with("stopped the runner")));
        assert!(compare(ended.get("c"), "", "").is_none());
    }
}
