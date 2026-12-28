// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/Message.scala
//   compiler/src/dotty/tools/dotc/reporting/MessageKind.scala
//   compiler/src/dotty/tools/dotc/reporting/UniqueMessagePositions.scala
//! Errors and warnings, positioned at a point within a range of the source, or unpositioned.

mod category;
mod error_message_id;
mod reported;

pub use category::{Category, Nowarn};
pub use error_message_id::ErrorMessageId;
pub use reported::{Pass, ReportedAt};

use crate::source::Offset;

/// dotty's `Message.rewriteNotice`, appended to messages about rewritable syntax.
pub fn rewrite_notice(what: &str, version: &str, options: &str) -> String {
    let source = if version.is_empty() { String::new() } else { format!("-source {version}") };
    let opts = match (source.is_empty(), options.is_empty()) {
        (_, true) => source,
        (true, false) => options.to_string(),
        (false, false) => format!("{source} {options}"),
    };
    format!("\n{what} can be rewritten automatically under -rewrite {opts}.")
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    /// A warning `-Wconf` makes an info: shown, but not counted as a warning.
    Info,
    Warning,
    Error,
}

/// What dotty's `Message` class tells besides the text: the `ErrorMessageID`, the
/// `MessageKind` and whether `explain` is non-empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageId {
    pub code: ErrorMessageId,
    pub kind: &'static str,
    pub explained: bool,
}

/// A message's text, and its id; plain text has none (`NoExplanationID`, `NoKind`).
#[derive(Clone, Debug)]
pub struct Message {
    pub text: String,
    pub id: Option<MessageId>,
}

impl Message {
    /// A `SyntaxMsg` with error id `code` and an explanation.
    pub fn syntax(code: ErrorMessageId, text: impl Into<String>) -> Self {
        Message { text: text.into(), id: Some(MessageId { code, kind: "Syntax", explained: true }) }
    }

    /// A message of `kind`, dotty's `MessageKind.message`, with error id `code` and an explanation.
    pub fn of_kind(code: ErrorMessageId, kind: &'static str, text: impl Into<String>) -> Self {
        Message { text: text.into(), id: Some(MessageId { code, kind, explained: true }) }
    }

    pub fn without_explanation(mut self) -> Self {
        if let Some(id) = &mut self.id {
            id.explained = false;
        }
        self
    }
}

impl From<String> for Message {
    fn from(text: String) -> Self {
        Message { text, id: None }
    }
}

impl From<&str> for Message {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub level: Level,
    pub start: Offset,
    pub end: Offset,
    /// Where the `^` goes; `None` for a diagnostic without a position.
    pub offset: Option<Offset>,
    pub message: String,
    pub id: Option<MessageId>,
    /// Whether the error is about input ending where more was expected.
    pub incomplete: bool,
    /// The range whose offsets hide later diagnostics: `start..end`, or for one about inlined
    /// code the position inside it, with the mark of another source for one in a library.
    pub logged: (Offset, Offset),
    /// The ranges a `@nowarn` silences the warning by enclosing one of, if not `start..end`: for
    /// a macro's warning about inlined code, the position inside it and the calls around it
    /// (dotty's `inlinePosStack`).
    pub nowarn_at: Option<Box<[(Offset, Offset)]>>,
    /// The phase of dotty that reports it.
    pub phase: Phase,
    /// Whether it reports the error of a refusal of the typer, taken back with a failed trial.
    pub for_refusal: bool,
    /// The pass over the unit's files and the file at which it was reported, if one of those
    /// passes reported it.
    pub reported: Option<ReportedAt>,
    /// The category of a warning, if it has one.
    pub category: Option<Category>,
    /// The full name of the deprecated definition a deprecation warning is about.
    pub origin: Option<String>,
    /// The warnings a summary counts.
    pub counted: Option<Counted>,
}

/// The warnings a summary counts.
#[derive(Clone, Debug)]
pub struct Counted {
    /// The option that shows them.
    pub option: &'static str,
    /// How often each was reported, by the hash of its position and message.
    pub warnings: std::collections::BTreeMap<u64, usize>,
}

/// The phases of dotty in which its reporter receives diagnostics, in their order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    /// The parser, the typer or a phase before the pattern matcher.
    #[default]
    Typer,
    /// The pattern matcher or a later phase before erasure.
    PatternMatcher,
    /// Erasure, after SemanticDB's `AppendDiagnostics`.
    Erasure,
    /// A phase after erasure, as `TailRec`, or the backend.
    AfterErasure,
    /// The end of the run, after all phases.
    RunEnd,
}

impl Diagnostic {
    /// The offset as the oracle prints it: a number, or `-` without a position.
    pub fn pos(&self) -> String {
        self.offset.map_or("-".into(), |o| o.to_string())
    }

    /// Moves each position of the diagnostic, its logged range too, to where `to` maps it.
    pub fn moved(&mut self, to: impl Fn(Offset) -> Offset) {
        (self.start, self.end, self.offset) = (to(self.start), to(self.end), self.offset.map(&to));
        self.logged = (to(self.logged.0), to(self.logged.1));
        if let Some(ranges) = &mut self.nowarn_at {
            ranges.iter_mut().for_each(|r| *r = (to(r.0), to(r.1)));
        }
    }

    /// Whether a `@nowarn` annotating range `start..end` encloses the warning.
    pub fn in_nowarn(&self, (start, end): (Offset, Offset)) -> bool {
        let within = |&(s, e): &(Offset, Offset)| start <= s && e <= end;
        match &self.nowarn_at {
            Some(ranges) => ranges.iter().any(within),
            None => within(&(self.start, self.end)),
        }
    }
}

#[derive(Default)]
pub struct Diagnostics {
    pub items: Vec<Diagnostic>,
    /// The `@nowarn` annotations typed so far.
    pub nowarns: Box<[Nowarn]>,
}

impl Diagnostics {
    pub fn error(&mut self, offset: Offset, message: impl Into<Message>) {
        self.error_at(offset, offset, offset, message);
    }

    pub fn error_at(&mut self, start: Offset, end: Offset, offset: Offset, message: impl Into<Message>) {
        self.push(Level::Error, start, end, Some(offset), message.into(), false);
    }

    pub fn error_unpositioned(&mut self, message: impl Into<Message>) {
        self.push(Level::Error, 0, 0, None, message.into(), false);
    }

    /// An error at `offset` about input ending where more was expected.
    pub fn incomplete_input_error(&mut self, offset: Offset, message: impl Into<Message>) {
        self.push(Level::Error, offset, offset, Some(offset), message.into(), true);
    }

    pub fn warning(&mut self, offset: Offset, message: impl Into<Message>) {
        self.warning_at(offset, offset, offset, message);
    }

    pub fn warning_at(&mut self, start: Offset, end: Offset, offset: Offset, message: impl Into<Message>) {
        self.push(Level::Warning, start, end, Some(offset), message.into(), false);
    }

    pub fn warning_unpositioned(&mut self, message: impl Into<Message>) {
        self.push(Level::Warning, 0, 0, None, message.into(), false);
    }

    fn push(
        &mut self,
        level: Level,
        start: Offset,
        end: Offset,
        offset: Option<Offset>,
        m: Message,
        incomplete: bool,
    ) {
        let Message { text: message, id } = m;
        let (logged, phase, for_refusal, reported) = ((start, end), Phase::Typer, false, None);
        let d = Diagnostic {
            level,
            start,
            end,
            offset,
            message,
            id,
            incomplete,
            logged,
            nowarn_at: None,
            phase,
            for_refusal,
            reported,
            category: None,
            origin: None,
            counted: None,
        };
        self.items.push(d);
    }

    /// Orders the diagnostics by the phase that reports them, keeping the order within a phase.
    pub fn sort_by_phase(&mut self) {
        self.items.sort_by_key(|d| d.phase);
    }

    /// Drops, of diagnostics sorted by phase, those of the phases after the first with an error,
    /// which dotty does not run (`Phase.isRunnable`).
    pub fn stop_after_errors(&mut self) {
        if let Some(last) = self.items.iter().find(|d| d.level == Level::Error).map(|d| d.phase) {
            self.items.retain(|d| d.phase <= last);
        }
    }

    /// Puts copies of `earlier` before these diagnostics.
    pub fn preceded_by(&mut self, earlier: &Diagnostics) {
        self.items.splice(0..0, earlier.items.iter().cloned());
        self.nowarns = earlier.nowarns.iter().chain(&self.nowarns).cloned().collect();
    }

    /// Moves the diagnostics and `@nowarn` annotations of `later` after these.
    pub fn append(&mut self, mut later: Diagnostics) {
        self.items.append(&mut later.items);
        self.nowarns = self.nowarns.iter().chain(&later.nowarns).cloned().collect();
    }

    pub fn has_errors(&self) -> bool {
        self.items.iter().any(|d| d.level == Level::Error)
    }

    /// Counts the errors reported so far.
    pub fn error_count(&self) -> usize {
        self.items.iter().filter(|d| d.level == Level::Error).count()
    }

    /// Whether the only errors are incomplete-input errors, and there is one (dotty's
    /// `ParseResult.isIncomplete`).
    pub fn is_incomplete(&self) -> bool {
        let errors = || self.items.iter().filter(|d| d.level == Level::Error);
        errors().any(|d| d.incomplete) && errors().all(|d| d.incomplete)
    }

    /// The diagnostics dotty's reporter shows: one per logged position unless of higher severity
    /// (`UniqueMessagePositions`); all unpositioned ones.
    pub fn unique(&self) -> Vec<&Diagnostic> {
        let mut shown: Vec<&Diagnostic> = Vec::new();
        let mut at: rustc_hash::FxHashMap<Offset, Level> = Default::default();
        for d in &self.items {
            if d.offset.is_some() {
                let (start, end) = d.logged;
                if (start..=end).any(|o| at.get(&o).is_some_and(|&l| l >= d.level)) {
                    continue;
                }
                for o in start..=end {
                    at.insert(o, d.level);
                }
            }
            shown.push(d);
        }
        shown
    }

    /// Drops the diagnostics `unique` hides, keeping those dotty's reporter shows: of a phase
    /// repeating what an earlier one reported, as erasure's unreachable case of a type test the
    /// typer checked already, only the first stays.
    pub fn drop_hidden(&mut self) {
        self.items = self.unique().into_iter().cloned().collect();
    }
}
