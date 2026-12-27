//! Where the time of a run goes: self time per phase, source file and class, and counters.

use super::Universe;
use crate::SymbolId;
use rustc_hash::FxHashMap;
use std::time::{Duration, Instant};

/// What time is charged to: a phase, and the source file and the class it works on where it
/// knows them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Place {
    pub phase: &'static str,
    pub file: Option<u32>,
    pub class: Option<SymbolId>,
}

impl Place {
    /// Names `phase` working on no file in particular.
    pub fn of(phase: &'static str) -> Place {
        Place { phase, file: None, class: None }
    }

    /// Names `phase` working on source file `file` of the unit.
    pub fn file(phase: &'static str, file: usize) -> Place {
        Place { phase, file: Some(file as u32), class: None }
    }
}

/// How often the operations that explain a run's time ran.
#[derive(Clone, Copy, Default, Debug)]
pub struct Counters {
    pub subtype_checks: u64,
    pub implicit_searches: u64,
    pub completions: u64,
    pub inline_expansions: u64,
}

impl Counters {
    /// Adds the counts of `other` to these.
    pub fn include(&mut self, other: Counters) {
        self.subtype_checks += other.subtype_checks;
        self.implicit_searches += other.implicit_searches;
        self.completions += other.completions;
        self.inline_expansions += other.inline_expansions;
    }
}

/// The counters of a run and, once `start_profile` was called, the self time of its places.
#[derive(Default)]
pub struct Profile {
    pub counters: Counters,
    spans: Option<Box<Spans>>,
}

/// The self time of each place: the time from entering it until another place is entered, so
/// that the times of all places add up to the time profiled.
struct Spans {
    at: Place,
    since: Instant,
    spent: FxHashMap<Place, Duration>,
    /// The length of the source of each class entered with one, in bytes.
    sizes: FxHashMap<SymbolId, u32>,
}

/// The self time of a place, its class by full name with the bytes of its source, 0 if unknown.
#[derive(Clone, Debug)]
pub struct ProfileRow {
    pub phase: &'static str,
    pub file: Option<u32>,
    pub class: Option<String>,
    pub bytes: u32,
    pub spent: Duration,
}

impl Universe {
    /// Starts charging the time of the run to places, that from `since` on to phase `open`; does
    /// nothing without `since`.
    pub fn start_profile(&mut self, since: Option<Instant>) {
        let (spent, sizes) = Default::default();
        self.profile.spans =
            since.map(|since| Box::new(Spans { at: Place::of("open"), since, spent, sizes }));
    }

    /// Whether `start_profile` was called and `take_profile` not yet.
    pub fn profiles(&self) -> bool {
        self.profile.spans.is_some()
    }

    /// Charges the time since the last entry to the place entered then and enters `place`; gives
    /// the place left, to enter again afterwards. Does nothing without a profile.
    pub fn profile_at(&mut self, place: Place) -> Place {
        let Some(p) = &mut self.profile.spans else { return place };
        let now = Instant::now();
        *p.spent.entry(p.at).or_default() += now - p.since;
        p.since = now;
        std::mem::replace(&mut p.at, place)
    }

    /// Enters, as `profile_at`, the phase in progress working in `file` on the class that `sym`
    /// is or lies in, `bytes` the length of that class's source if `sym` is the class.
    pub fn profile_within(&mut self, file: usize, sym: SymbolId, bytes: Option<u32>) -> Place {
        let Some(phase) = self.profile.spans.as_ref().map(|p| p.at.phase) else { return Place::default() };
        let mut class = Some(sym);
        while let Some(c) = class.filter(|&c| !self.is_class(c)) {
            class = self.symbol(c).owner;
        }
        if let Some((p, bytes)) = self.profile.spans.as_mut().zip(bytes) {
            p.sizes.insert(sym, bytes);
        }
        self.profile_at(Place { phase, file: Some(file as u32), class })
    }

    /// Ends the profile and gives its rows, ordered by phase, file and class.
    pub fn take_profile(&mut self) -> Vec<ProfileRow> {
        self.profile_at(Place::default());
        let Some(p) = self.profile.spans.take() else { return Vec::new() };
        let row = |(at, spent): (&Place, &Duration)| ProfileRow {
            phase: at.phase,
            file: at.file,
            class: at.class.map(|c| self.full_name(c)),
            bytes: at.class.and_then(|c| p.sizes.get(&c).copied()).unwrap_or(0),
            spent: *spent,
        };
        let mut rows: Vec<ProfileRow> = p.spent.iter().map(row).collect();
        rows.sort_by(|a, b| (a.phase, a.file, &a.class).cmp(&(b.phase, b.file, &b.class)));
        rows
    }
}
