// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The answers to the questions macros ask the typer between runs.

use super::{Answer, Inlining, Question, Unsupported};
use crate::typer::AMBIGUOUS;
use syntax::ast::Span;
use tasty::TypeId;

impl Inlining<'_> {
    /// Answers question `asked` of a macro: an implicit search, an argument found placed at the
    /// start of the outermost call (dotty's `Implicits.search` in `QuotesImpl`), the children
    /// of a sealed class, or a definition completed.
    pub fn answer(&mut self, asked: &Question) -> Result<Answer, Unsupported> {
        let at = self.outermost_span;
        let search = match asked {
            Question::Implicit(search) => search,
            &Question::Children(s) => {
                let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
                let children = self.host.macro_children(lent, s).map_err(|r| Unsupported::from((at, r)))?;
                return Ok(Answer::Children(children));
            }
            &Question::Complete(s) => {
                let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
                self.host.complete_for_macro(lent, s);
                return Ok(Answer::Completed);
            }
        };
        match self.summon_ignoring(search.pt, at, (&search.ignored, &search.locals), true) {
            Ok(Some(f)) => {
                self.tpd.get_mut(f).span = Span::at(at.start());
                Ok(Answer::Found(f))
            }
            Ok(None) => Ok(Answer::Missing(self.search_explanation(search.pt, false))),
            Err(e) if e.refusal == AMBIGUOUS => {
                Ok(Answer::Ambiguous(self.search_explanation(search.pt, true)))
            }
            Err(refused) => Err(refused),
        }
    }

    /// `Host::search_explanation` of the search of `pt` just made.
    fn search_explanation(&mut self, pt: TypeId, ambiguous: bool) -> String {
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        self.host.search_explanation(lent, pt, ambiguous)
    }
}
