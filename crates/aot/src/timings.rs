//! The wall time of the phases of a build and of parts of them, and the sizes behind them, which
//! `--timings` prints.

use std::time::{Duration, Instant};

pub struct Timings {
    last: Instant,
    phases: Vec<(&'static str, Duration)>,
    /// Parts of phases: phase, part, time.
    parts: Vec<(&'static str, &'static str, Duration)>,
    /// Sizes behind the phases: what, how many.
    counts: Vec<(&'static str, usize)>,
}

impl Timings {
    pub fn new() -> Self {
        Timings { last: Instant::now(), phases: Vec::new(), parts: Vec::new(), counts: Vec::new() }
    }

    /// Records that the build had `n` of `what`, such as allocated classes.
    pub fn count(&mut self, what: &'static str, n: usize) {
        self.counts.push((what, n));
    }

    /// Ends `phase`, which ran since the previous one ended.
    pub fn lap(&mut self, phase: &'static str) {
        let now = Instant::now();
        self.phases.push((phase, now.duration_since(self.last)));
        self.last = now;
    }

    /// Adds `time` to `part` of `phase`.
    pub fn part(&mut self, phase: &'static str, part: &'static str, time: Duration) {
        match self.parts.iter_mut().find(|p| p.0 == phase && p.1 == part) {
            Some(p) => p.2 += time,
            None => self.parts.push((phase, part, time)),
        }
    }

    pub fn print(&self) {
        for (phase, time) in &self.phases {
            eprintln!("{phase:<24} {:>8.3} s", time.as_secs_f64());
            for (_, part, time) in self.parts.iter().filter(|p| p.0 == *phase) {
                eprintln!("  of which {part:<14} {:>8.3} s", time.as_secs_f64());
            }
        }
        for (what, n) in &self.counts {
            eprintln!("{what:<24} {n:>8}");
        }
    }
}
