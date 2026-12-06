// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/EtaExpansion.scala
//! The receiver and arguments of `Select.overloaded`'s application lifted into values, as dotty's
//! `liftFun` and `liftArgs` do.

use super::Fallible;
use crate::host::Host;
use tasty::{Type, TypeId};
use typer::inlining::Purity;
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// Lifts receiver `qual` of a method with default arguments if `defaults`, kept if a literal,
    /// `this`, `new` or an idempotent reference, else lifted; of another method kept if
    /// idempotent (dotty's `liftApp` of a `Select`).
    pub fn lifted_prefix(
        &mut self,
        qual: TNodeId,
        defs: &mut Vec<TNodeId>,
        defaults: bool,
    ) -> Fallible<TNodeId> {
        let idempotent = |h: &mut Host| h.pure(|p| p.is_idempotent_expr(qual));
        let keep = match *self.tpd.tree(qual) {
            T::Literal { .. } | T::This { .. } | T::New { .. } => true,
            T::Ident { .. } | T::Select { .. } => idempotent(self),
            _ => !defaults && idempotent(self),
        };
        if keep { Ok(qual) } else { self.lifted(qual, "", defaults, defs) }
    }

    /// Lifts argument `arg`, inside its `NamedArg` (dotty's `liftArg`).
    pub fn lifted_arg(
        &mut self,
        arg: TNodeId,
        prefix: &str,
        complex: bool,
        defs: &mut Vec<TNodeId>,
    ) -> Fallible<TNodeId> {
        let T::NamedArg { name, arg: inner } = *self.tpd.tree(arg) else {
            return self.lifted(arg, prefix, complex, defs);
        };
        let lifted = self.lifted(inner, prefix, complex, defs)?;
        if lifted == inner {
            return Ok(arg);
        }
        let (span, tpe) = (self.tpd.span(arg), self.tpd.get(lifted).tpe);
        Ok(self.tpd.node(T::NamedArg { name, arg: lifted }, span, tpe, None))
    }

    /// `rhs`, or a reference to `val prefix$N = rhs` added to `defs`, `$N$` for no prefix, unless
    /// a pure path if `complex`, else pure (dotty's `lift` of `LiftComplex` and `LiftImpure`).
    fn lifted(
        &mut self,
        rhs: TNodeId,
        prefix: &str,
        complex: bool,
        defs: &mut Vec<TNodeId>,
    ) -> Fallible<TNodeId> {
        if self.pure(|p| if complex { p.is_pure_path(rhs) } else { p.is_pure_expr(rhs) }) {
            return Ok(rhs);
        }
        let name = match prefix {
            "" => self.fresh.unique(&mut self.names),
            p => self.fresh_in_file(&format!("{p}$")),
        };
        let name = self.names.text(name).to_owned();
        let owner = self.owner;
        let (def, r) = self.reflect().let_(owner, &name, rhs, 0)?;
        defs.push(def);
        Ok(r)
    }

    /// Tells whether the argument of a parameter of type `p` may be lifted: not by-name, not
    /// `@InlineParam`.
    pub fn is_lifted_param(&mut self, p: TypeId) -> bool {
        match *self.u.ty(p) {
            Type::ByName(_) => false,
            Type::Annotated(_, annot) => self
                .u
                .class_symbol(annot)
                .is_none_or(|c| self.u.full_name(c) != "scala.annotation.internal.InlineParam"),
            _ => true,
        }
    }

    /// Runs `f` on the purity checks of the host's trees.
    pub fn pure<R>(&mut self, f: impl FnOnce(&mut Purity<'_>) -> R) -> R {
        let none = Default::default();
        f(&mut Purity { u: &mut self.u, tpd: &self.tpd, with_inits: &none })
    }
}
