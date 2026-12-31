// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! The uses of `PolyFunction` other than as a refinement of `apply`, and classes extending a
//! context function.

use super::Typer;
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use names::{nme, tpnme};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::{SymbolId, Type, TypeId};

/// The error of a class with a parent deriving from `PolyFunction`.
const RESERVED: &str = "`PolyFunction` marker trait is reserved for compiler generated refinements";

/// The error of a reference to `PolyFunction` outside a refinement.
const NO_REFINEMENTS: &str = "PolyFunction subtypes must refine the apply method";

/// The error of a refinement of `PolyFunction` by a method other than `apply`.
const NOT_APPLY: &str = "PolyFunction only supports apply method refinements";

/// The error of a refinement of `PolyFunction` by an `apply` of other parameters.
const INVALID_APPLY: &str = "Implementation restriction: PolyFunction apply must have exactly one parameter list \
     and optionally type arguments. No by-name nor varags are allowed.";

impl Typer<'_> {
    /// Notes an error at the first of `parents` of class `cls` deriving from `PolyFunction`, as
    /// `PolyTrait` in `class C extends PolyTrait` for `trait PolyTrait extends PolyFunction`
    /// (dotty's `checkPolyFunctionExtension`), and one at `span`, the class name, if a parent is a context
    /// function class, as in `trait F extends (Int ?=> Unit)` (E166, dotty's
    /// `CannotExtendContextFunction` in `RefChecks.checkParents`).
    pub fn check_function_parents(&mut self, cls: SymbolId, parents: &[TNodeId], span: Span) {
        let poly = self.resolve_full_name(crate::defn::POLY_FUNCTION, true);
        let mut classes = Vec::new();
        for &p in parents {
            let tpe = self.tpd.tpe(p);
            classes.extend(self.u.class_symbol(tpe).map(|c| (p, c)));
        }
        let reserved = classes.iter().find(|&&(_, c)| poly.is_some_and(|poly| self.u.derives_from(c, poly)));
        if let Some(&(p, _)) = reserved {
            self.post_typer_error(self.tpd.span(p), Message::from(RESERVED.to_owned()));
        }
        if classes.iter().any(|&(_, c)| self.is_context_function_class(c)) {
            let class = self.syms.described(self.u, cls);
            let text = format!("{class} cannot extend a context function class");
            let id =
                MessageId { code: ErrorMessageId::CannotExtendFunction, kind: "Syntax", explained: false };
            self.refchecks_error(span, Message { text, id: Some(id) });
        }
    }

    /// Whether `c` is a `ContextFunctionN` of package `scala` (dotty's `isContextFunctionClass`).
    fn is_context_function_class(&self, c: SymbolId) -> bool {
        let s = self.u.symbol(c);
        let digits = s.name.strip_prefix(tpnme::CONTEXT_FUNCTION);
        s.owner == Some(self.u.defn().scala) && digits.is_some_and(|d| d.parse::<usize>().is_ok())
    }

    /// Reports each reference to `PolyFunction` in unit `root` outside a refinement, in the type
    /// of a value, method or parameter or in a refined type, as `val p: PolyFunction`, and each
    /// refinement of `PolyFunction` by no method, by a method other than `apply` or by an
    /// `apply` with other than one parameter list or with a by-name or repeated parameter, as
    /// `PolyFunction { def apply: Int }` (dotty's `checkPolyFunctionType` as `PostTyper` runs
    /// it).
    pub fn check_poly_function_types(&mut self, root: TNodeId) {
        let Some(poly) = self.resolve_full_name(crate::defn::POLY_FUNCTION, true) else { return };
        let mut checked = Vec::new();
        let mut enter = |tpd: &mut Tpd, t: TNodeId, _| {
            match *tpd.tree(t) {
                T::ValDef { tpt, .. } | T::DefDef { tpt, .. } => checked.push(tpt),
                T::RefinedTypeTree { .. } => checked.push(t),
                _ => {}
            }
            Walk::Children
        };
        let owner = self.u.root();
        tpd::traverse(&mut self.tpd, root, owner, &mut enter);
        let mut reported = FxHashSet::default();
        for tpt in checked {
            for (at, msg) in self.poly_function_problems(tpt, poly) {
                if reported.insert((at.start(), at.end())) {
                    self.error_at(at, msg.to_owned());
                }
            }
        }
    }

    /// The problems with `PolyFunction`, class `poly`, in type tree `tpt` and where they lie.
    fn poly_function_problems(&mut self, tpt: TNodeId, poly: SymbolId) -> Vec<(Span, &'static str)> {
        let mut found = Vec::new();
        let mut refined = Vec::new();
        let owner = self.u.root();
        let u = &mut *self.u;
        let mut enter = |tpd: &mut Tpd, t: TNodeId, _| match *tpd.tree(t) {
            T::RefinedTypeTree { tpt, refinements }
                if tpd
                    .get(tpt)
                    .tpe
                    .and_then(|tpe| u.class_symbol(tpe))
                    .is_some_and(|c| u.derives_from(c, poly)) =>
            {
                if tpd.items(refinements).is_empty() {
                    found.push((tpd.span(t), NO_REFINEMENTS));
                }
                refined.extend(tpd.items(refinements).iter().copied());
                Walk::Skip
            }
            T::Ident { .. } | T::Select { .. } if tpd.sym(t) == Some(poly) => {
                found.push((tpd.span(t), NO_REFINEMENTS));
                Walk::Skip
            }
            _ => Walk::Children,
        };
        tpd::traverse(&mut self.tpd, tpt, owner, &mut enter);
        for r in refined {
            let (&T::DefDef { name, .. }, Some(sym)) = (self.tpd.tree(r), self.tpd.sym(r)) else { continue };
            let info = self.u.info(sym);
            if self.text(name.name) != nme::APPLY {
                found.push((self.tpd.span(r), NOT_APPLY));
            } else if !self.is_valid_poly_function_info(info) {
                found.push((self.tpd.span(r), INVALID_APPLY));
            }
        }
        found
    }

    /// Whether `info` is a method type of one parameter list, optionally polymorphic, without
    /// by-name or repeated parameters (dotty's `PolyFunctionOf.isValidPolyFunctionInfo`).
    fn is_valid_poly_function_info(&mut self, info: TypeId) -> bool {
        let info = match *self.u.ty(info) {
            Type::Poly { result, .. } => result,
            _ => info,
        };
        let Some(m) = self.u.method(info) else { return false };
        let (result, params) = (m.result, m.params.iter().map(|&(_, p)| p).collect::<Vec<_>>());
        !matches!(self.u.ty(result), Type::Method { .. } | Type::Poly { .. })
            && params
                .into_iter()
                .all(|p| !matches!(self.u.ty(p), Type::ByName(_)) && self.u.repeated_elem(p).is_none())
    }
}
