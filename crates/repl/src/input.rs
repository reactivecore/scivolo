// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   repl/src/dotty/tools/repl/ParseResult.scala
//! What an input is, as dotty's `ParseResult` tells: nothing, a command, syntax errors, or
//! statements.

use crate::commands::{self, Command};
use crate::report;
use syntax::ast::{Ast, NodeId};
use syntax::config::Config;
use syntax::diag::Diagnostics;
use syntax::names::{FreshNames, Names};
use syntax::parse::Parser;
use syntax::source::SourceFile;

/// The statements of an input.
pub struct Parsed {
    pub source: SourceFile,
    pub ast: Ast,
    pub stats: Vec<NodeId>,
    /// The settings, with those the input's language imports chose.
    pub cfg: Config,
    /// The warnings so far.
    pub diags: Diagnostics,
}

impl Parsed {
    /// The lines of the diagnostics so far and `more`, of an input that does not compile.
    pub fn errors(&mut self, more: Diagnostics, width: usize) -> Vec<String> {
        self.diags.items.extend(more.items);
        report::compile_errors(&self.source, &self.diags, width)
    }
}

pub enum Input {
    Empty,
    Command(Command),
    Errors(Vec<String>),
    Stats(Box<Parsed>),
}

/// Whether `text` ends where more input is expected (dotty's `ParseResult.isIncomplete`).
pub fn is_incomplete(text: &str) -> bool {
    if text.trim().is_empty() || commands::parse(text).is_some() {
        return false;
    }
    let source = SourceFile::maybe_incomplete("<incomplete-handler>", text);
    let mut names = Names::default();
    let mut p = Parser::new(&source, &mut names, Config::default());
    p.parse_stats();
    p.s.diags.is_incomplete()
}

/// `text` parsed as the input of source `name`, with fresh names from `fresh`; errors drawn
/// `width` columns wide.
pub fn classify(name: &str, text: &str, names: &mut Names, fresh: &mut FreshNames, width: usize) -> Input {
    if text.trim().is_empty() {
        return Input::Empty;
    }
    if let Some(command) = commands::parse(text) {
        return Input::Command(command);
    }
    let parsed = parse(SourceFile::new(name, text), names, fresh);
    if parsed.diags.has_errors() {
        return Input::Errors(report::syntax_errors(&parsed.source, &parsed.diags, width));
    }
    if text.starts_with("//>") {
        return Input::Errors(vec![report::DIRECTIVES.to_owned()]);
    }
    if parsed.stats.is_empty() {
        return Input::Empty;
    }
    Input::Stats(Box::new(parsed))
}

/// The statements of `source`, syntax errors or not, with fresh names from `fresh`.
pub fn parse(source: SourceFile, names: &mut Names, fresh: &mut FreshNames) -> Parsed {
    let mut p = Parser::new(&source, names, Config { interactive: true, ..Config::default() });
    p.fresh = std::mem::take(fresh);
    p.ast.add_lines(&source);
    let stats = p.parse_stats();
    *fresh = std::mem::take(&mut p.fresh);
    let (ast, cfg, diags) = (std::mem::take(&mut p.ast), p.s.cfg, std::mem::take(&mut p.s.diags));
    drop(p);
    Parsed { source, ast, stats, cfg, diags }
}

#[cfg(test)]
mod tests {
    use super::{Input, classify, is_incomplete};

    #[test]
    fn blank_inputs_are_empty() {
        for text in ["", "  \t\n ", "// c", "/* c */ ;"] {
            let input = classify("t", text, &mut Default::default(), &mut Default::default(), 80);
            assert!(matches!(input, Input::Empty), "{text:?}");
        }
    }

    #[test]
    fn directives_are_refused() {
        for text in ["//> using dep x", "//> using dep x\n1"] {
            let input = classify("t", text, &mut Default::default(), &mut Default::default(), 80);
            assert!(matches!(input, Input::Errors(e) if e == [crate::report::DIRECTIVES]), "{text:?}");
        }
    }

    #[test]
    fn incomplete_inputs() {
        assert!(is_incomplete("def f(x: Int) ="));
        assert!(is_incomplete("object O:\n  val x = 1"));
        assert!(!is_incomplete("1 + 1"));
        assert!(!is_incomplete("val x = )"));
        assert!(!is_incomplete(":help"));
        assert!(!is_incomplete(""));
    }
}
