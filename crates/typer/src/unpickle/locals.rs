// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! Blocks with their local definitions, closures of local methods and inlined trees with their
//! bindings, typed as `TypeAssigner` types them: a type referring to the locals avoided.

use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tree as T};
use tasty::tags::*;
use tasty::{NodeId, SymbolId, TypeId, View, view};

impl Unpickler<'_> {
    /// `BLOCK`: its local values and methods defined first, so that they may refer to each other.
    pub fn block(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let locals = self.define_locals(&k[1..])?;
        let mut stats = Vec::new();
        for &s in &k[1..] {
            stats.push(match self.tag(s) {
                VALDEF | DEFDEF => self.local_def(s)?,
                TYPEDEF => self.type_def(s)?,
                IMPORT | EXPORT => self.import_or_export(s)?,
                _ => self.term(s)?,
            });
        }
        let expr = self.term(k[0])?;
        self.read_local_annotations();
        let tpe = self.avoiding(self.tpd.tpe(expr), &locals)?;
        let stats = self.tpd.list(&stats);
        Ok(self.bare(T::Block { stats, expr }, Some(tpe), None))
    }

    /// Defines the symbols of the local definitions among statements `stats`: those of the others
    /// entered first, then the classes with their members, then the infos of all but the classes
    /// checked (dotty's `indexStats`).
    fn define_locals(&mut self, stats: &[NodeId]) -> Result<Vec<SymbolId>, Refusal> {
        let is_class = |p: &Self, s: NodeId| matches!(view(p.ast(), s), View::TypeDef { is_class: true, .. });
        let others: Vec<NodeId> = stats
            .iter()
            .copied()
            .filter(|&s| matches!(self.tag(s), VALDEF | DEFDEF | TYPEDEF) && !is_class(self, s))
            .collect();
        let mut entered = Vec::new();
        for &s in &others {
            if self.u.defined_at(self.file, s).is_none() {
                entered.push(self.enter_definition(s, self.owner, false)?);
            }
        }
        let mut members = Vec::new();
        for &s in stats {
            if is_class(self, s) {
                self.enter_class(s, self.owner, false, &mut members)?;
            }
        }
        for s in members.into_iter().chain(entered) {
            self.complete_definition(s)?;
        }

        let mut locals = Vec::new();
        for &s in stats {
            match self.tag(s) {
                VALDEF | DEFDEF | TYPEDEF => locals.push(self.define_local(s)?),
                _ => {}
            }
        }
        let own = |p: &Self, &l: &SymbolId| {
            p.u.symbol(l).tree.is_some_and(|(f, d)| f == p.file && stats.contains(&d))
        };
        Ok(locals.into_iter().filter(|l| own(self, l)).collect())
    }

    /// `INLINED`: an expansion inlined into the body, after the definitions binding its
    /// arguments; its call a trace.
    pub fn inlined(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let View::Inlined { expr, call, bindings } = view(self.ast(), id) else {
            return Err("inlined tree read from TASTy");
        };
        let bindings = bindings.to_vec();
        let locals = self.define_locals(&bindings)?;
        let bindings = bindings.into_iter().map(|b| self.local_def(b)).collect::<Result<Vec<_>, _>>()?;
        let call = match call {
            Some(c)
                if matches!(
                    self.tag(self.ast().deref(c)),
                    TYPEREFdirect | TYPEREFsymbol | TYPEREF | IDENTtpt | SELECTtpt
                ) =>
            {
                Some(self.tpt(c)?)
            }
            Some(_) => return Err("an inlined call of another kind than a call trace"),
            None => None,
        };
        let expansion = self.term(expr)?;
        let tpe = self.avoiding(self.tpd.tpe(expansion), &locals)?;
        let bindings = self.tpd.list(&bindings);
        Ok(self.bare(T::Inlined { call, bindings, expansion }, Some(tpe), None))
    }

    /// `LAMBDA`: the closure of a local method, typed by its target or as a function.
    pub fn closure(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let View::Lambda { meth, target } = view(self.ast(), id) else {
            return Err("closure of another kind read from TASTy");
        };
        let meth = self.term(meth)?;
        let tpt = target.map(|t| self.tpt(t)).transpose()?;
        let tpe = match tpt {
            Some(t) => self.tpd.tpe(t),
            None => self.function_type(meth)?,
        };
        let env = self.tpd.list(&[]);
        Ok(self.bare(T::Closure { env, meth, tpt }, Some(tpe), None))
    }

    /// `tpe`, the type of an expression after definitions of `locals`, widened if it refers to
    /// them (dotty's `avoid`); refused if that does not avoid them.
    pub fn avoiding(&mut self, tpe: TypeId, locals: &[SymbolId]) -> Result<TypeId, Refusal> {
        let mentions = |u: &tasty::Universe, t: TypeId| {
            u.any_part(t, &mut |u, part| u.sym_of(part).is_some_and(|x| locals.contains(&x)))
        };
        if !mentions(self.u, tpe) {
            return Ok(tpe);
        }
        let widened = self.u.widen(tpe);
        if !mentions(self.u, widened) {
            return Ok(widened);
        }
        self.class_parents_avoiding(widened, locals).ok_or("type referring to locals read from TASTy")
    }
}
