// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The operations over `TypeRepr`s: names, printing, construction and member types.

use super::{Fallible, unsupported};
use crate::host::Host;
use crate::show_code::printed::Printed;
use names::nme;
use tasty::tags::OPAQUE;
use tasty::{Kind, NO_TYPE, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree as T};

/// How many aliases `dealias_keeping`, `known_parts` and `class_behind` follow at most.
pub const DEALIAS_STEPS: u32 = 100;

impl Host {
    pub fn show_type(&mut self, t: TypeId) -> Fallible<String> {
        let outer = self.outer_param_names(t);
        Ok(self.u.show_source_within(t, true, false, outer)?)
    }

    pub fn show_type_ansi(&mut self, t: TypeId) -> Fallible<String> {
        let outer = self.outer_param_names(t);
        Ok(self.u.show_source_within(t, true, true, outer)?)
    }

    pub fn show_type_short(&mut self, t: TypeId) -> Fallible<String> {
        let outer = self.outer_param_names(t);
        Ok(self.u.show_source_within(t, false, false, outer)?)
    }

    pub fn show_type_structure(&mut self, t: TypeId) -> Fallible<Printed> {
        self.type_structure(t)
    }

    pub fn type_name(&mut self, t: TypeId) -> Fallible<String> {
        match *self.u.ty(t) {
            Type::Sym(_, s) | Type::Package(s) => Ok(self.u.symbol(s).name.clone()),
            Type::TypeRef(_, n) | Type::TermRef(_, n) | Type::Refined(_, n, _) => {
                Ok(self.u.name(n).to_owned())
            }
            _ => unsupported("the name of an unnamed type"),
        }
    }

    /// Applies `tycon` to `targs`, none giving `tycon`: a polymorphic type gives its result for
    /// them (dotty's `TypeApplications.appliedTo`), refused for another number of arguments.
    pub fn applied_to(&mut self, tycon: TypeId, targs: Vec<TypeId>) -> Fallible<TypeId> {
        if targs.is_empty() {
            return Ok(tycon);
        }
        if let Some(poly) = self.u.poly(tycon) {
            let (binder, names, result) = (poly.binder, poly.names(), poly.result);
            if names.len() != targs.len() {
                return unsupported("appliedTo of a polymorphic type with another number of arguments");
            }
            let origin = self.binder_origins.get(&binder).copied().unwrap_or(binder);
            let method = self.u.method_of_binder(origin);
            return Ok(typer::instantiate_poly(&mut self.u, result, (binder, &names), &targs, method));
        }
        let t = self.u.intern_applied(tycon, &targs);
        Ok(self.u.beta_reduced(t))
    }

    pub fn dealias(&mut self, t: TypeId) -> TypeId {
        self.dealias_keeping(t, false)
    }

    /// Dealiases `t` up to a reference to a match alias, or to an opaque type if
    /// `keep_opaques` (dotty's `dealias`, whose `TypeAlias` excludes match aliases).
    pub fn dealias_keeping(&mut self, mut t: TypeId, keep_opaques: bool) -> TypeId {
        for _ in 0..DEALIAS_STEPS {
            let reference = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
            let opaque = keep_opaques
                && self.u.referenced(reference).is_some_and(|s| self.u.symbol(s).flags.has(OPAQUE));
            if opaque || self.u.referenced_alias(reference).is_some_and(|a| self.u.is_match(a)) {
                break;
            }
            match self.u.dealias_step(t) {
                next if next == t => break,
                next => t = next,
            }
        }
        t
    }

    /// Simplifies `t`, its match types reduced (dotty's `TypeRepr.simplified`); refuses a
    /// reduction over its budget.
    pub fn simplified(&mut self, t: TypeId) -> Fallible<TypeId> {
        let exhausted = std::mem::take(&mut self.u.budgets.reductions_exhausted);
        let simplified = typer::fully_simplified(&mut self.u, t);
        let refused = std::mem::replace(&mut self.u.budgets.reductions_exhausted, exhausted);
        match refused {
            true => unsupported("TypeRepr.simplified of a match type whose reduction is refused"),
            false => Ok(simplified),
        }
    }

    pub fn by_name(&mut self, t: TypeId) -> TypeId {
        self.u.intern_type(Type::ByName(t))
    }

    pub fn is_singleton(&mut self, t: TypeId) -> bool {
        self.u.is_dealiased_singleton(t)
    }

    pub fn base_classes(&mut self, t: TypeId) -> Fallible<Vec<SymbolId>> {
        self.completed_in(t)?;
        if *self.u.ty(t) == NO_TYPE {
            return Ok(Vec::new());
        }
        let d = self.u.dealias(t);
        let w = self.u.widen(d);
        let c = self.u.class_symbol(w).ok_or("baseClasses of a type without a class")?;
        Ok(self.u.linearization(c))
    }

    /// The type of member `s` seen from `t`; a parameterless method's as a by-name type, an
    /// alias's as its alias, a class's as a reference to it; refused as `completed` refuses `s`
    /// and `completed_parts` refuses `t`.
    pub fn member_type(&mut self, t: TypeId, s: SymbolId) -> Fallible<TypeId> {
        self.completed(s)?;
        self.completed_parts(t)?;
        if let Some(p) = self.repeated_param(s)? {
            return Ok(p);
        }
        if self.u.is_class(s) {
            let member = self.u.symbol(s).owner.is_some_and(|o| self.u.is_class(o));
            return Ok(self.u.intern_type(Type::Sym(member.then_some(t), s)));
        }
        let m = self.u.term_type(Some(t), s);
        let m = typer::effective_constructor_info(&mut self.u, s, m, Some(t));
        let m = self.as_dotty_info(s, m);
        let shape = self.u.ty(m);
        let method = matches!(shape, Type::Method { .. } | Type::Poly { .. });
        let bounds = match shape {
            Type::Bounds(..) | Type::Alias(_) => true,
            Type::Lambda { result, .. } => self.u.bounds(*result).is_some(),
            _ => false,
        };
        Ok(match self.u.symbol(s).kind {
            Kind::Def if !method => self.u.intern_type(Type::ByName(m)),
            Kind::Type if !bounds => self.u.intern_type(Type::Alias(m)),
            _ => m,
        })
    }

    pub fn term_ref(&mut self, qual: TypeId, name: String) -> Fallible<TypeId> {
        self.reflect().term_ref(qual, &name)
    }

    /// The annotation tree of annotated type `t`, `new ann(5)` of `Int @ann(5)`, with the references
    /// in its arguments mapped as in `t`; a `new` of its type alone if `t` was made without a tree
    /// or its library's tree is not read.
    pub fn annotation(&mut self, t: TypeId) -> Fallible<TNodeId> {
        let Some((_, annot)) = self.u.annotated(t) else {
            return unsupported("AnnotatedType.annotation of another type");
        };
        if let Some(held) = self.u.types().held_annotation(t) {
            typer::unpickle::read_annotation(&mut self.u, &mut self.tpd, &mut self.names, held);
            if let Some(Ok(tree)) = self.tpd.held_annotation(&self.u, held) {
                return Ok(tree);
            }
        }
        let span = self.expansion;
        let tpt = self.tpd.node(T::TypeTree { inferred: false }, span, Some(annot), None);
        Ok(self.tpd.node(T::New { tpt }, span, Some(annot), None))
    }

    /// Returns `underlying` annotated with annotation tree `annot`.
    pub fn annotated_type(&mut self, underlying: TypeId, annot: TNodeId) -> TypeId {
        self.tpd.annotated_by_made(&mut self.u, underlying, annot)
    }

    pub fn symbol_ref(&mut self, s: SymbolId) -> TypeId {
        self.reflect().symbol_ref(s)
    }

    /// The qualifier of a reference to `s` without a prefix (dotty's `owner.thisType`): the `this`
    /// of its package, the empty one for a definition at the root, or static owner, no prefix for
    /// a package's own type or a local; `Err` for a member of another class.
    pub fn qualifier(&mut self, s: SymbolId) -> Fallible<TypeId> {
        let package = |h: &Host, s| h.u.symbol(s).kind == Kind::Package;
        let t = match self.u.symbol(s).owner {
            _ if package(self, s) => Type::NoPrefix,
            Some(o) if package(self, o) => {
                let owner = if o == self.u.root() { self.empty_package() } else { o };
                return Ok(self.package_this_of(owner));
            }
            Some(o) if self.u.is_class(o) && self.u.is_static_symbol(s) => {
                Type::This(self.u.intern_type(Type::Sym(None, o)))
            }
            Some(o) if self.u.is_class(o) => {
                return unsupported("the qualifier of a class member without its prefix");
            }
            _ => Type::NoPrefix,
        };
        Ok(self.u.intern_type(t))
    }

    /// The type `<repeated>[T]` of `s` if it is a repeated parameter of a method, as its
    /// method's type states it (dotty's info of a repeated parameter); `Err` for one of a
    /// polymorphic method.
    fn repeated_param(&mut self, s: SymbolId) -> Fallible<Option<TypeId>> {
        let sym = self.u.symbol(s);
        let (name, Some(owner)) = (sym.name.clone(), sym.owner) else { return Ok(None) };
        if sym.kind != Kind::Param || self.u.symbol(owner).kind != Kind::Def {
            return Ok(None);
        }
        let (mut t, mut poly) = (self.u.info(owner), false);
        while let Type::Poly { result, .. } | Type::Method { result, .. } = *self.u.ty(t) {
            if let Some(m) = self.u.method(t)
                && let Some(&(_, p)) = m.params.iter().find(|&&(n, _)| self.u.name(n) == name)
            {
                let repeated = self
                    .u
                    .class_symbol(p)
                    .is_some_and(|c| self.u.symbol(c).name == nme::REPEATED_PARAM_CLASS);
                return match (repeated, poly) {
                    (true, true) => unsupported("memberType of a repeated parameter of a polymorphic method"),
                    _ => Ok(repeated.then_some(p)),
                };
            }
            poly |= self.u.poly(t).is_some();
            t = result;
        }
        Ok(None)
    }
}
