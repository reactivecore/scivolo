// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/Diagnostic.scala
//   compiler/src/dotty/tools/dotc/report.scala
//! The categories of warnings that `-Wconf:cat=` names, and `@nowarn` annotations.

use super::{Diagnostics, Message};
use crate::source::Offset;

/// The category of a warning (dotty's subclasses of `ConditionalWarning`): deprecation, feature
/// and unchecked warnings show under their option and otherwise only count in a summary.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Category {
    /// A warning on the compiler options.
    Configuration,
    Deprecation,
    Feature,
    Unchecked,
}

impl Category {
    /// Names the option that shows the warnings of the category, as dotty's summary does; none
    /// for configuration warnings, always shown.
    pub fn option(self) -> Option<&'static str> {
        match self {
            Category::Configuration => None,
            Category::Deprecation => Some("-deprecation"),
            Category::Feature => Some("-feature"),
            Category::Unchecked => Some("-unchecked"),
        }
    }
}

/// A `@nowarn` annotation, on a definition or an expression (dotty's `registerNowarn`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nowarn {
    /// Where the annotation is, `start..end`, the position of `-Wunused:nowarn`'s warning.
    pub annotation: (Offset, Offset),
    /// The range of the definition or expression annotated, `start..end`.
    pub range: (Offset, Offset),
    /// The filter: `""` for `@nowarn` and `@nowarn()`, `None` where the argument is no constant
    /// string (dotty's filter `none`, which matches nothing).
    pub filter: Option<String>,
    /// Where the argument is, the position of the warning on a filter that does not parse.
    pub filter_at: Offset,
}

impl Nowarn {
    /// Moves each position of the annotation to where `to` maps it.
    pub fn moved(&mut self, to: impl Fn(Offset) -> Offset) {
        self.annotation = (to(self.annotation.0), to(self.annotation.1));
        self.range = (to(self.range.0), to(self.range.1));
        self.filter_at = to(self.filter_at);
    }
}

impl Diagnostics {
    /// Reports a warning of `category` at `offset` within `start..end`, with the full name of
    /// the deprecated definition, `origin`, that `-Wconf:origin=` matches (dotty's
    /// `report.deprecationWarning`, `featureWarning`, `uncheckedWarning`).
    pub fn conditional_warning_at(
        &mut self,
        category: Category,
        start: Offset,
        end: Offset,
        offset: Offset,
        message: impl Into<Message>,
        origin: Option<String>,
    ) {
        self.warning_at(start, end, offset, message);
        let d = self.items.last_mut().expect("just reported");
        (d.category, d.origin) = (Some(category), origin);
    }

    /// Reports a warning of `category` without a position.
    pub fn conditional_warning_unpositioned(&mut self, category: Category, message: impl Into<Message>) {
        self.warning_unpositioned(message);
        self.items.last_mut().expect("just reported").category = Some(category);
    }

    /// Records `@nowarn` annotation `nowarn`, unless it is recorded.
    pub fn add_nowarn(&mut self, nowarn: Nowarn) {
        if !self.nowarns.contains(&nowarn) {
            self.nowarns = self.nowarns.iter().cloned().chain([nowarn]).collect();
        }
    }
}
