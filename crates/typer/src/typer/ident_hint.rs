// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/DidYouMean.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The message of dotty's `MissingIdent`: the wrong-kind note or the "did you mean" hint.

use super::Typer;
use super::edit_distance::{close, distance};
use super::errors;
use crate::ctx::Ctx;
use syntax::diag::Message;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// `MissingIdent` for `missing`, a type if `is_type`, the function of an application if
    /// `applied`, in `ctx`; `None` where its text is not certain. An applied term's hint also
    /// names classes, which have constructor proxies (dotty's `kindOK` with `isApplied`).
    pub fn missing_ident(
        &mut self,
        missing: &str,
        is_type: bool,
        applied: bool,
        ctx: Ctx,
    ) -> Option<Message> {
        let units: Vec<u16> = missing.encode_utf16().collect();
        let near = |n: &str| close(&units, n) || close(&units, n.trim_end_matches('$'));
        let b = self.bindings(ctx)?;
        let all = self.candidates(ctx, &near)?;
        let placed = |n: &String| {
            let mut bound = b.found.iter().chain(&b.renamed);
            bound.any(|(f, ..)| f == n) || b.left_out.contains(n) || b.hidden.contains(n)
        };
        let unplaced = all.iter().filter(|n| !placed(n));
        let mut doubtful: Vec<String> =
            b.unknown.iter().filter(|n| near(n)).chain(unplaced).cloned().collect();
        let (mut wrong, mut module) = (false, false);
        for &(ref name, sym, _) in b.found.iter().chain(&b.renamed) {
            let shown = if self.u.is_module_class(sym) { name.trim_end_matches('$') } else { name.as_str() };
            if shown == missing && self.kind_ok(sym, !is_type, false)? {
                wrong = true;
                module |= self.u.is_module(sym);
            }
        }
        if wrong {
            let maybe_module = is_type && !module && doubtful.iter().any(|n| n == missing);
            return (!maybe_module).then(|| errors::wrong_kind(missing, is_type, module));
        }
        let hidden = b.renamed.iter().any(|(n, ..)| n == missing);
        let mut found = Vec::new();
        for (name, sym, site) in b.found.into_iter().chain(b.renamed) {
            if !near(&name) {
                continue;
            }
            match self.kind_ok(sym, is_type, applied) {
                Some(false) => {}
                Some(true) if close(&units, &name) => {
                    match distance(&units, &name.encode_utf16().collect::<Vec<_>>()) {
                        0 if hidden => return Some(errors::not_found(missing, is_type, "")),
                        0 => return None,
                        d => found.push((d, name, sym, site)),
                    }
                }
                _ => doubtful.push(name),
            }
        }
        found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let mut qualifying: Vec<(usize, String, bool)> = Vec::new();
        for (d, name, sym, site) in found {
            if self.is_accessible_from(sym, site, ctx) {
                qualifying.push((d, name, self.u.symbol(sym).kind.is_type()));
            }
        }
        let Some((best, first, first_type)) = qualifying.first().cloned() else {
            return doubtful.is_empty().then(|| errors::not_found(missing, is_type, ""));
        };
        let at_best = qualifying[1..].iter().take_while(|(d, ..)| *d == best);
        let alts: Vec<String> =
            at_best.filter(|(_, n, t)| (n, *t) != (&first, first_type)).map(|(_, n, _)| n.clone()).collect();
        let dist = |n: &str| distance(&units, &n.trim_end_matches('$').encode_utf16().collect::<Vec<_>>());
        let extra: Vec<&String> = doubtful.iter().filter(|n| **n != first && dist(n) <= best).collect();
        let others = alts.iter().filter(|n| **n != first).count();
        if extra.iter().any(|n| !alts.contains(*n)) || !extra.is_empty() && others + extra.len() > 3 {
            return None;
        }
        Some(errors::not_found(missing, is_type, &errors::did_you_mean(&first, &alts)))
    }

    /// Whether binding `sym` is of the kind dotty's hint looks for; `None` where the hint may show
    /// it otherwise or leave it out, as an object's class.
    fn kind_ok(&mut self, sym: SymbolId, is_type: bool, applied: bool) -> Option<bool> {
        match (is_type, self.u.symbol(sym).kind) {
            (true, Kind::Class) if self.u.is_module_class(sym) => None,
            (false, Kind::Class) if applied => Some(!self.u.is_module_class(sym)),
            (false, Kind::Package) => None,
            (true, k) => Some(k.is_type()),
            (false, k) => Some(k.is_term()),
        }
    }
}
