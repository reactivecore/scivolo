// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The alternative `Select.overloaded` takes (dotty's `resolveOverloaded` and `compare`).

use super::named_arguments::{AFTER_NAMED, Argument, reordered};
use super::overload_alternatives::Alternative;
use super::{Fallible, unsupported};
use crate::host::Host;
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// Finds the alternative of `members` with as many type parameters as `targs`, applicable to
    /// `terms`, some of them named, its result conforming to `to`, and better than the others;
    /// refused if there is none, or if it takes a wider number than an argument is, as a `Long` for
    /// `1`, or repeated arguments.
    pub fn most_specific(
        &mut self,
        qual: TNodeId,
        members: &[SymbolId],
        (targs, terms): (&[TypeId], &[TNodeId]),
        to: Option<TypeId>,
    ) -> Fallible<SymbolId> {
        let args: Vec<Argument<TypeId>> = terms.iter().map(|&t| self.typed_argument(t)).collect();
        let mut alternatives = Vec::new();
        for &m in members {
            let info = self.u.info(m);
            if self.u.poly(info).map_or(0, |p| p.params.len()) != targs.len() {
                continue;
            }
            let Ok(fun) = self.selected(qual, m, targs) else { continue };
            let Some(alternative) = self.alternative(m, fun)? else { continue };
            let fits = match to {
                Some(to) => self.result_conforms(fun, to)?,
                None => true,
            };
            if fits {
                alternatives.push(alternative);
            }
        }

        let Some(best) = self.best(&alternatives.iter().collect::<Vec<_>>(), &args)? else {
            return unsupported("Select.overloaded without one most specific applicable alternative");
        };
        let ordered = reordered(&best.names, &args)?;
        if best.repeated && !ordered.last().is_some_and(|&a| self.is_sequence(a)) {
            return unsupported("Select.overloaded of an overloaded alternative with repeated arguments");
        }
        let mut given = ordered.iter().zip(&best.params).filter_map(|(&a, &p)| Some((a?, p)));
        if !best.repeated && !given.all(|(a, p)| self.u.is_subtype(a, p)) {
            return unsupported("Select.overloaded of an overloaded alternative that takes a wider number");
        }
        Ok(best.symbol)
    }

    /// Reads the name and the type of argument `t`.
    fn typed_argument(&self, t: TNodeId) -> Argument<TypeId> {
        match *self.tpd.tree(t) {
            T::NamedArg { name, arg } => {
                Argument { name: Some(self.names.text(name.name).to_owned()), value: self.tpd.tpe(arg) }
            }
            _ => Argument { name: None, value: self.tpd.tpe(t) },
        }
    }

    /// Finds the one of `alternatives` applicable to `args` that is better than the other
    /// applicable ones, else the best of those with one explicit clause, else of those without
    /// default arguments (dotty's `resolveOverloaded1`).
    fn best<'a>(
        &mut self,
        alternatives: &[&'a Alternative],
        args: &[Argument<TypeId>],
    ) -> Fallible<Option<&'a Alternative>> {
        let mut applicable = Vec::new();
        for &a in alternatives {
            if self.is_applicable(a, args)? {
                applicable.push(a);
            }
        }
        for (i, a) in applicable.iter().enumerate() {
            let mut better = true;
            for (j, b) in applicable.iter().enumerate() {
                better = better && (i == j || self.is_better(a, b)?);
            }
            if better {
                return Ok(Some(a));
            }
        }

        let simpler: [fn(&Alternative) -> bool; 2] = [|a| !a.curried, |a| !a.defaults.contains(&true)];
        for is_simpler in simpler {
            let kept: Vec<_> = alternatives.iter().copied().filter(|a| is_simpler(a)).collect();
            if !applicable.is_empty() && !kept.is_empty() && kept.len() < alternatives.len() {
                return self.best(&kept, args);
            }
        }
        Ok(None)
    }

    /// Determines whether alternative `a` is better than `b`: by a point for being as good and one
    /// for a class that derives from the other's, where one point each is a draw (dotty's
    /// `compareWithTypes`).
    fn is_better(&mut self, a: &Alternative, b: &Alternative) -> Fallible<bool> {
        let (wins, loses) = (self.is_as_good(a, b)?, self.is_as_good(b, a)?);

        let (Some(x), Some(y)) = (self.u.symbol(a.symbol).owner, self.u.symbol(b.symbol).owner) else {
            return Ok(wins && !loses);
        };
        if x != y && self.u.derives_from(x, y) {
            return Ok(wins || !loses);
        }
        Ok(wins && !loses && (x == y || !self.u.derives_from(y, x)))
    }

    /// Determines whether `b` is applicable to the parameters of `a`, repeated ones only if it has
    /// some itself, or `a` has none (dotty's `isAsGood`).
    fn is_as_good(&mut self, a: &Alternative, b: &Alternative) -> Fallible<bool> {
        let args: Vec<_> = a.params.iter().map(|&value| Argument { name: None, value }).collect();
        Ok(a.params.is_empty() || (!a.repeated || b.repeated) && self.is_applicable(b, &args)?)
    }

    /// Determines whether `alternative` is applicable to `args`, a parameter without an argument
    /// only if it has a default one, also to a sequence `xs*` as its repeated ones (dotty's
    /// `Application.matchArgs`).
    fn is_applicable(&mut self, alternative: &Alternative, args: &[Argument<TypeId>]) -> Fallible<bool> {
        let ordered = match reordered(&alternative.names, args) {
            Ok(ordered) => ordered,
            Err(refusal) if refusal == AFTER_NAMED => return unsupported(AFTER_NAMED.text),
            Err(_) => return Ok(false),
        };
        let params = &alternative.params;
        let single = params.len() - usize::from(alternative.repeated);
        if !alternative.repeated && ordered.len() > single {
            return Ok(false);
        }
        let has_default = |i: usize| alternative.defaults[i];
        if !(ordered.len()..single).all(has_default) {
            return Ok(false);
        }
        Ok(ordered.iter().enumerate().all(|(i, &arg)| {
            let Some(arg) = arg else { return i < single && has_default(i) };
            let last = alternative.repeated && i == single && i + 1 == ordered.len();
            let sequence = if last { self.u.repeated_elem(arg) } else { None };
            self.is_compatible(sequence.unwrap_or(arg), params[i.min(params.len() - 1)])
        }))
    }

    /// Determines whether `a` is a subtype of `b` or a narrower number (dotty's `isCompatible`
    /// without implicit conversions).
    fn is_compatible(&mut self, a: TypeId, b: TypeId) -> bool {
        self.u.is_subtype(a, b) || typer::widens_to(&mut self.u, a, b)
    }

    /// Determines whether an argument of type `arg` is a sequence `xs*`.
    fn is_sequence(&mut self, arg: Option<TypeId>) -> bool {
        arg.is_some_and(|a| self.u.repeated_elem(a).is_some())
    }
}
