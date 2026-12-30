// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! The signatures the members of a quote's local classes were pickled with, before its types are
//! spliced.

use super::{Refusal, Unpickler};
use crate::defn::type_ref;
use crate::signatures::{info_params_sig, params_sig};
use crate::tpd::print::symbols::full_name_prefix;
use names::name_kinds::TERM_FILLER;
use rustc_hash::FxHashSet;
use tasty::{Kind, Symbol, SymbolId, Type, TypeId, Universe};

impl Unpickler<'_> {
    /// Records that spliced type symbol `sym`, defined by `def`, stands for an abstract type bounded
    /// by `pickled`, the type of its hole, in the signatures of the quote read.
    pub fn record_pickled_hole(&mut self, sym: SymbolId, def: tasty::NodeId, pickled: TypeId) {
        let bounds = self.u.intern_type(Type::Bounds(tasty::NOTHING, pickled));
        let abstracted = self.spliced_type_symbol(def, bounds);
        self.u.enter_tree_alias((self.file, def), sym);
        let abstracted = type_ref(self.u, abstracted);
        self.pickled_holes.push((sym, abstracted));
    }

    /// Retains the methods of `methods` pickled with the parameter signature `sig`. A class the
    /// quote read defines has the name `M$._$Item` in `sig` where the quote is in a method of
    /// object `M`, and `Use$._$Item` where `Use` calls the macro: if no signature is `sig`, the
    /// parts of the names before the quote's own definitions may differ. Refused if the methods
    /// match for different places of the quote: overloads on two classes `Item` of one quote, one
    /// in a method of the quote.
    pub fn pickled_with(&mut self, methods: Vec<SymbolId>, sig: &[String]) -> Result<Vec<SymbolId>, Refusal> {
        let (mut exact, mut placed, mut places) = (Vec::new(), Vec::new(), Vec::new());
        for s in methods {
            let params = self.pickled_params_sig(s);
            if params == sig {
                exact.push(s);
            } else if self.holes.is_some()
                && let Some(place) = self.quote_place(&params, sig)
            {
                placed.push(s);
                places.push(place);
            }
        }
        if !exact.is_empty() {
            return Ok(exact);
        }

        places.dedup();
        match places.len() > 1 {
            true => Err("selection of a method overloaded on classes of one name in a quote"),
            false => Ok(placed),
        }
    }

    /// Determines the start `M$._$` of the names that the classes of the quote read have in `sig`,
    /// if it is that of all of them and `sig` is else the signature `params` of a method.
    fn quote_place<'s>(&self, params: &[String], sig: &'s [String]) -> Option<&'s str> {
        if params.len() != sig.len() {
            return None;
        }
        let here = full_name_prefix(self.u, self.meth);
        let mut place = None;
        for (param, pickled) in params.iter().zip(sig).filter(|(param, pickled)| param != pickled) {
            let start = pickled.strip_suffix(param.strip_prefix(&here)?)?;
            let class = start.trim_end_matches(TERM_FILLER);
            if class == start || !class.ends_with('.') || place.is_some_and(|p| p != start) {
                return None;
            }
            place = Some(start);
        }
        place
    }

    /// Determines the parameter part of the signature method `s` was pickled with: the spliced
    /// type symbols of the quote read stand for abstract types bounded by the types of their holes,
    /// as in dotty's unpickling before `spliceTypes`, also in the bounds of the type parameters and
    /// type members of the quote (`T <: V`).
    fn pickled_params_sig(&mut self, s: SymbolId) -> Vec<String> {
        let info = self.u.info(s);
        let pickled = self.before_splicing(info);
        match pickled == info {
            true => params_sig(self.u, s),
            false => info_params_sig(self.u, pickled),
        }
    }

    /// `t` before the types of the quote read are spliced.
    fn before_splicing(&mut self, t: TypeId) -> TypeId {
        if self.pickled_holes.is_empty() {
            return t;
        }
        let t = self.without_singletons(t);
        for s in self.type_symbols(t) {
            self.record_bounded_by_hole(s);
        }
        let holes = &self.pickled_holes;
        self.u.map_type(t, &mut |u, part| {
            let r = referenced(u, part)?;
            holes.iter().find(|&&(x, _)| x == r).map(|&(_, t)| t)
        })
    }

    /// `t` with each singleton type `x.type` outside a path made the type of `x`, whose bounds the
    /// types before splicing change.
    fn without_singletons(&mut self, t: TypeId) -> TypeId {
        self.u.map_type(t, &mut |u, part| match u.ty(part) {
            Type::Sym(..) | Type::TermRef(..) | Type::TypeRef(..) => Some(u.widen(part)),
            _ => None,
        })
    }

    /// Records an abstract type standing for type parameter or type member `s` of the quote read,
    /// if its bounds or alias refer to a spliced type, with those before splicing.
    fn record_bounded_by_hole(&mut self, s: SymbolId) {
        let recorded = |p: &Self, s| p.pickled_holes.iter().any(|&(x, _)| x == s);
        let (mut seen, mut todo) = (FxHashSet::default(), vec![s]);
        let mut spliced = false;
        while let Some(r) = todo.pop().filter(|_| !spliced) {
            spliced = recorded(self, r);
            if !spliced && seen.insert(r) {
                let info = self.u.info(r);
                todo.extend(self.type_symbols(info));
            }
        }
        if !spliced || recorded(self, s) {
            return;
        }

        let symbol = Symbol { decls: Vec::new(), tree: None, ..self.u.symbol(s).clone() };
        let abstracted = self.u.define(symbol);
        self.u.unenter(abstracted);
        let reference = type_ref(self.u, abstracted);
        self.pickled_holes.push((s, reference));
        let info = self.u.info(s);
        let info = self.before_splicing(info);
        self.u.set_info(abstracted, info);
    }

    /// The type parameters, type members and spliced types of the quote read among the parts of `t`.
    fn type_symbols(&mut self, t: TypeId) -> Vec<SymbolId> {
        let mut found = Vec::new();
        self.u.any_part_mut(t, &mut |u, part| {
            found.extend(referenced(u, part).filter(|&s| {
                let s = u.symbol(s);
                matches!(s.kind, Kind::Type | Kind::TypeParam) && s.tree.is_some_and(|(f, _)| f == self.file)
            }));
            false
        });
        found
    }
}

/// Determines the symbol `t` refers to, also as the type parameter or member `C.this.T` of a class.
fn referenced(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    match *u.ty(t) {
        Type::TypeRef(prefix, _) if u.this_of(prefix).is_some() => u.resolve_ref(t),
        _ => u.sym_of(t),
    }
}
