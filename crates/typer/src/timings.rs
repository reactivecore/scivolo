//! Wall time per stage of a compiler run.

use std::time::{Duration, Instant};

/// A stage of a compiler run, in the order it runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Open,
    Parse,
    Index,
    Bodies,
    Pickling,
    Finish,
    Lowering,
    Codegen,
    Writing,
    Javac,
}

impl Stage {
    /// Every stage in the order it runs.
    pub const ALL: [Stage; 10] = [
        Stage::Open,
        Stage::Parse,
        Stage::Index,
        Stage::Bodies,
        Stage::Pickling,
        Stage::Finish,
        Stage::Lowering,
        Stage::Codegen,
        Stage::Writing,
        Stage::Javac,
    ];

    /// Names the stage as `--timings` prints it.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Open => "open",
            Stage::Parse => "parse",
            Stage::Index => "index",
            Stage::Bodies => "bodies",
            Stage::Pickling => "pickling",
            Stage::Finish => "finish",
            Stage::Lowering => "lowering",
            Stage::Codegen => "codegen",
            Stage::Writing => "writing",
            Stage::Javac => "javac",
        }
    }
}

/// A point in time a stage started at; none where the platform has no clock
/// (`wasm32-unknown-unknown`, the browser build), where every stage takes no time.
#[derive(Clone, Copy, Debug)]
pub struct Started(Option<Instant>);

impl Started {
    /// Reads the clock.
    pub fn now() -> Started {
        let clockless = cfg!(all(target_family = "wasm", target_os = "unknown"));
        Started((!clockless).then(Instant::now))
    }

    /// The time since this start.
    pub fn elapsed(self) -> Duration {
        self.0.map_or(Duration::ZERO, |i| i.elapsed())
    }
}

/// The wall time spent in each stage so far, summed over the typings of a unit; of a profiled
/// run also the self times of its places and its counters.
#[derive(Clone, Default, Debug)]
pub struct Timings {
    spent: [Duration; Stage::ALL.len()],
    pub rows: Vec<tasty::ProfileRow>,
    pub counters: tasty::Counters,
}

impl Timings {
    /// Adds the time since `start` to `stage`.
    pub fn add(&mut self, stage: Stage, start: Started) {
        self.add_duration(stage, start.elapsed());
    }

    /// Adds `spent` to `stage`.
    pub fn add_duration(&mut self, stage: Stage, spent: Duration) {
        self.spent[stage as usize] += spent;
    }

    /// Adds the time since `start` to `stage`, less the time stage `inner`, run within it, took
    /// meanwhile: `inner_before` is what `inner` had at `start`.
    pub fn add_outer(&mut self, stage: Stage, start: Started, (inner, inner_before): (Stage, Duration)) {
        let inner_spent = self.get(inner).saturating_sub(inner_before);
        self.add_duration(stage, start.elapsed().saturating_sub(inner_spent));
    }

    /// Adds the times of `other` to these.
    pub fn include(&mut self, other: &Timings) {
        Stage::ALL.iter().for_each(|&s| self.add_duration(s, other.get(s)));
        self.rows.extend(other.rows.iter().cloned());
        self.counters.include(other.counters);
    }

    /// Ends the profile of `u`, if it has one, and adds its self times and the counters of `u`.
    pub fn add_profile(&mut self, u: &mut tasty::Universe) {
        self.rows.extend(u.take_profile());
        self.counters.include(u.profile.counters);
    }

    /// The time spent in `stage`.
    pub fn get(&self, stage: Stage) -> Duration {
        self.spent[stage as usize]
    }

    /// Formats one line per stage, then the sum and the `total` wall time of the run.
    pub fn lines(&self, total: Duration) -> Vec<String> {
        let line = |name: &str, d: Duration| format!("timing {name} {:.3}", d.as_secs_f64());
        let mut lines: Vec<String> = Stage::ALL.iter().map(|&s| line(s.name(), self.get(s))).collect();
        lines.push(line("stages", self.spent.iter().sum()));
        lines.push(line("total", total));
        lines
    }
}
