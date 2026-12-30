//! The host as the VM's natives of `QuoteHost` reach it.

use super::{Expr, Host, Unpickled};
use crate::reflect::{COMPLETING, Fallible};
use typer::Refusal;
use typer::inlining::{MacroRefusal, SplicedQuote};
use typer::unpickle::{QuotedType, quote, quoted_type};

/// The refusals of the natives become `Unsupported` exceptions with their text, which hand them
/// to `refuse`.
impl vm::QuoteHost for Host {
    fn unpickle_expr(&mut self, pickled: &str, types: &[u32]) -> Result<u32, &'static str> {
        let answer = self.unpickled_expr(pickled, types);
        self.as_native(answer)
    }

    fn unpickle_type(&mut self, pickled: &str, types: &[u32]) -> Result<u32, &'static str> {
        let answer = self.decoded(pickled, types).and_then(|(bytes, types)| {
            let lent = (&mut self.u, &mut self.tpd, &mut self.names);
            Ok(match quoted_type(lent, bytes, self.owner, &types)? {
                Ok(QuotedType { tpe, span }) => self.add_spanned_type(tpe, span),
                Err(p) => self.add_pattern(p),
            })
        });
        self.as_native(answer)
    }

    fn hole_count(&self, quote: u32) -> u32 {
        let Some(Expr::Quote(q)) = self.exprs.get(quote as usize) else { return 0 };
        q.holes.len() as u32
    }

    fn hole(&self, quote: u32, hole: u32) -> Option<vm::Hole> {
        let Some(Expr::Quote(q)) = self.exprs.get(quote as usize) else { return None };
        let h = q.holes.get(hole as usize)?;
        Some((h.index, h.args.clone()))
    }

    fn fill_hole(&mut self, quote: u32, hole: u32, expr: u32) -> Result<(), &'static str> {
        let fill = self.tree(expr).ok().map(|t| self.tpd.get(t).tpe);
        if let Some(Expr::Quote(q)) = self.exprs.get_mut(quote as usize)
            && let Some(h) = q.holes.get_mut(hole as usize)
            && let Some(fill_tpe) = fill
        {
            h.filled = Some(expr);
            let (root, placeholder) = (q.root, h.placeholder);
            let retyped = fill_tpe.map(|tpe| self.retype_around(root, placeholder, tpe));
            return self.as_native(retyped.transpose().map(|_| ()));
        }
        self.as_native(Err(Refusal::gap("a quote hole filled with an unknown expression")))
    }

    fn match_pattern(&mut self, scrutinee: u32, pattern: u32) -> Result<u32, &'static str> {
        let answer = self.match_expr(scrutinee, pattern);
        self.as_native(answer)
    }

    fn matched(&self, i: u32) -> Option<Result<u32, u32>> {
        self.matched.get(i as usize).copied()
    }

    fn reflect(&mut self, op: &str, args: &[i32], text: &[u16]) -> Result<vm::Reflected, &'static str> {
        let answer = self.run_reflect(op, args, text);
        self.as_native(answer)
    }

    fn wants_answer(&self) -> bool {
        self.typer.wanted.is_some()
    }

    fn cyclic(&self, what: &str) -> bool {
        what == COMPLETING.text
    }

    fn refuse(&mut self, what: &str) {
        let refusal = refusal_of(self.failed.take(), what);
        self.refusal.get_or_insert(refusal);
    }
}

/// The refusal of an `Unsupported` exception with text `what`: `failed`, the refusal a native
/// answered last, if it has that text, else a gap. The exception carries only its text: this is
/// the one place that takes a refusal's kind from its text.
fn refusal_of(failed: Option<Refusal>, what: &str) -> MacroRefusal {
    failed.filter(|r| r.text == what).map_or_else(|| MacroRefusal::gap(what), Into::into)
}

impl Host {
    /// `answer` as a native answers it, its refusal kept for `refuse`.
    fn as_native<T>(&mut self, answer: Fallible<T>) -> Result<T, &'static str> {
        self.failed = answer.as_ref().err().copied();
        answer.map_err(|r| r.text)
    }

    /// The expression pickled as `pickled`, its type holes filled with types `types`.
    fn unpickled_expr(&mut self, pickled: &str, types: &[u32]) -> Fallible<u32> {
        if let Some(&cached) = self.made.quote_cache.get(pickled).filter(|_| types.is_empty()) {
            return Ok(cached);
        }
        let (bytes, types) = self.decoded(pickled, types)?;
        let lent = (&mut self.u, &mut self.tpd, &mut self.names);
        let unpickled = match quote(lent, bytes, self.owner, &types)? {
            typer::unpickle::Unpickled::Quote(q) => q,
            typer::unpickle::Unpickled::Pattern(p) => return Ok(self.add_pattern(p)),
        };
        let file = unpickled.file;
        let SplicedQuote { root, holes, copies, annotations } = self.reflect().splice_types(unpickled)?;
        let annotated = annotations.iter().map(|&(s, _)| s).collect();
        self.made.quote_annotations.extend(annotations);
        self.note_quote_definitions(pickled, root, &copies);
        self.note_copies(copies);
        self.note_quote(root, file);
        let holes: Vec<_> = holes
            .into_iter()
            .map(|h| {
                let args = h.args.into_iter().map(|a| self.add_hole_arg(a)).collect();
                super::Hole { placeholder: h.node, index: h.index, args, filled: None }
            })
            .collect();
        let shared = types.is_empty() && holes.is_empty() && !self.reflect().defines(root);
        self.exprs.push(Expr::Quote(Unpickled { root, holes, seen: false, annotated }));
        let number = self.exprs.len() as u32 - 1;
        if shared {
            self.made.quote_cache.insert(pickled.to_owned(), number);
        }
        Ok(number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typer::RefusalKind;

    /// Keeps the kind of the refusal a native answered only for an exception with its text.
    #[test]
    fn refusal_of_an_exception() {
        let search = Refusal::search("a search");
        assert_eq!(refusal_of(Some(search), "a search"), search.into());
        assert_eq!(refusal_of(None, "a search").kind, RefusalKind::Gap);
        let other = refusal_of(Some(search), "a construct");
        assert_eq!(other, MacroRefusal::gap("a construct"));
    }
}
