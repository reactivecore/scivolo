//! The refusals and fatal warnings of a run on stderr.

use lower::{FileRefusal, Refusal};
use syntax::diag::{Diagnostics, Level};
use syntax::source::{SourceFile, Sources};

/// The files of a run the frontend refused, and the typings it took.
pub struct Refused<'a> {
    pub refused: &'a [FileRefusal],
    pub typings: usize,
    /// Whether the run wrote the classes of the files the frontend accepts.
    pub leave_out_refused: bool,
}

/// Prints the refusals of `run`, the first of each typing under `--leave-out-refused` after its
/// number, then the warnings, and `fatal` if they are made fatal; ends the process with status 1
/// if there are refusals or `fatal`.
pub fn report(run: &Refused, fatal: Option<&str>, (warnings, sources): (&Diagnostics, &[SourceFile])) {
    if run.leave_out_refused {
        eprintln!("typings: {}", run.typings);
    }
    for (i, r) in run.refused.iter().enumerate() {
        if run.leave_out_refused && (i == 0 || run.refused[i - 1].typing != r.typing) {
            eprintln!("typing {}", r.typing);
        }
        eprintln!("{}: {}", r.file, message(&r.refusal));
    }
    if warnings.items.iter().any(|w| w.level == Level::Warning) {
        let located = Sources::new(sources).unwrap_or_else(|e| fail(&e));
        for w in warnings.items.iter().filter(|w| w.level == Level::Warning) {
            let at = w.offset.map_or_else(String::new, |o| format!("{}: ", lower::position(&located, o)));
            eprintln!("warning: {at}{}", w.message);
        }
    }
    if let Some(message) = fatal {
        fail(message);
    }
    if !run.refused.is_empty() {
        std::process::exit(1);
    }
}

/// Prints `message` and ends the process with status 1.
pub fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1)
}

/// The message of `refusal` on one line.
pub fn message(refusal: &Refusal) -> String {
    refusal.what.replace("\n  ", " ")
}
