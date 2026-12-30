// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Single abstract method types that function values also implement (dotty's `SAMType`).

use super::{Refusal, Typer};
use names::{name_kinds, nme};
use tasty::tags::{INLINE, PRIVATE, SEALED, TRAIT};
use tasty::{Binding, Kind, SymbolId, Type, TypeId};

/// The refusal of a single abstract method type outside the subset.
const OUTSIDE: Refusal = Refusal::gap("single abstract method type outside the subset");

/// A single abstract method type: the method's parameter and result types, the base type of its
/// class that a function value implementing it gets (dotty's `samParent`), whether that conforms
/// to the type, unlike `S` to `S { def u: Int }`, and the method with the binder and names of its
/// parameters. Without that, dotty's `SAMType` still gives the method, its types as declared.
pub struct Sam {
    pub params: Vec<TypeId>,
    pub result: TypeId,
    pub parent: TypeId,
    pub fits: bool,
    /// Whether the method takes `using` parameters.
    pub contextual: bool,
    pub clause: SamClause,
}

pub type SamClause = (tasty::Binder, Vec<tasty::NameId>, SymbolId);

/// `parent` and `clause` of a `Sam`.
pub type SamParent = (TypeId, SamClause);

/// A type `dealiased` whose class has a single abstract method `method`: the type without its
/// refinements and its base type of the class.
pub struct SamBase {
    pub dealiased: TypeId,
    pub unrefined: TypeId,
    pub parent: TypeId,
    pub method: SymbolId,
}

impl Typer<'_> {
    /// The parameter and result types of the single abstract method of `t`, of `n` parameters,
    /// and `t`'s base type of the method's class (dotty's `SAMType`, `samParent`); `Err` for a
    /// single abstract method type outside the subset: with type variables unless `open`.
    pub fn sam_parts(&mut self, t: TypeId, n: usize, open: bool) -> Result<Option<Sam>, Refusal> {
        let t = self.zonk(t);
        let t = self.narrower_operand(t);
        let Some(sam) = self.sam_shape(t, n)?.filter(|sam| sam.fits) else { return Ok(None) };
        if !open && !self.is_fully_defined(t) && !self.is_partial_function(t) {
            return Err(OUTSIDE);
        }
        Ok(Some(sam))
    }

    /// `sam_parts` of `t` with type variables in it, for applicability only (dotty's `SAMType`
    /// in `SAMargOK`).
    pub fn sam_shape(&mut self, t: TypeId, n: usize) -> Result<Option<Sam>, Refusal> {
        Ok(self.sam_type(t)?.filter(|sam| sam.params.len() == n))
    }

    /// `sam_shape` of a method of any number of parameters.
    pub fn sam_type(&mut self, t: TypeId) -> Result<Option<Sam>, Refusal> {
        self.sam_of(t, false)
    }

    /// The single abstract method type `t` whose method takes `using` parameters, as
    /// `trait S { def go(using a: Int): Int }`, or `implicit` ones: a context function or a
    /// function implements it (dotty's `toFunctionType` of the method).
    pub fn implicit_sam(&mut self, t: TypeId) -> Result<Option<Sam>, Refusal> {
        self.sam_of(t, true)
    }

    /// The single abstract method type `t` whose method takes one clause, of `using` or `implicit`
    /// parameters if `implicit`.
    fn sam_of(&mut self, t: TypeId, implicit: bool) -> Result<Option<Sam>, Refusal> {
        let Some(base) = self.sam_base(t)? else { return Ok(None) };
        let (parent, fits) = self.refined_sam_parent(&base);
        let method = base.method;
        let info = match fits {
            true => {
                let info = self.u.member_info(parent, method);
                self.u.with_refined_aliases(info, parent)
            }
            false => self.u.info(method),
        };
        let method_type = self.u.method(info).filter(|m| m.implicit == implicit);
        let Some(Binding { binder, params, result, contextual, .. }) = method_type else { return Ok(None) };
        if matches!(self.u.ty(result), Type::Method { .. } | Type::Poly { .. }) {
            return Ok(None);
        }
        let (names, params) = params.iter().cloned().unzip();
        Ok(Some(Sam { params, result, parent, fits, contextual, clause: (binder, names, method) }))
    }

    /// Finds the single abstract method of `t`, a class type maybe refined, and `t`'s
    /// base type of the method's class, its wildcard arguments approximated (dotty's `samClass`,
    /// `possibleSamMethods`, `samParent` before its subtype test); `Err` for an inline method.
    pub fn sam_base(&mut self, t: TypeId) -> Result<Option<SamBase>, Refusal> {
        let t = self.zonk(t);
        let dealiased = self.u.dealias(t);
        let unrefined = self.without_aliased_refinements(dealiased);
        let Some(class) = self.u.class_symbol(unrefined) else { return Ok(None) };
        self.ensure_self(class);
        if self.u.given_self_type(class).is_some() {
            return Ok(None);
        }
        let Some(method) = self.sam_method(class) else { return Ok(None) };
        if self.u.symbol(method).flags.has(tasty::tags::INLINE) {
            return Err(Refusal::gap("single abstract method type of an inline method"));
        }
        if !self.no_args_needed(class) {
            return Ok(None);
        }
        let parent = self.u.base_type(unrefined, class).ok_or(OUTSIDE)?;
        self.complete(method);
        let parent = self.without_wildcard_args(parent, class, method);
        Ok(Some(SamBase { dealiased, unrefined, parent, method }))
    }

    /// Tells whether single abstract method type `parent`, a `Sam`'s, is a Java class, from a
    /// class file or Java source, whose method `method` has a repeated parameter; its function
    /// type takes an `Array` (dotty's `toFunctionType(isJava = samParent.classSymbol.is(JavaDefined))`).
    pub fn is_java_varargs_sam(&mut self, parent: TypeId, method: SymbolId) -> bool {
        let Some(c) = self.u.class_symbol(parent) else { return false };
        self.u.is_java_defined(c) && self.u.has_repeated_param(method)
    }

    /// The single abstract method of class `c`, neither final nor sealed, also of a concrete class
    /// that leaves it unimplemented (dotty's `samClass`); `apply` of `PartialFunction`.
    pub fn sam_method(&mut self, c: SymbolId) -> Option<SymbolId> {
        if self.u.is_class_final_as_in_jdk(c) || self.u.symbol(c).flags.has(SEALED) {
            return None;
        }
        if self.is_partial_function_class(c) {
            return self.class_members(c, nme::APPLY).first().copied();
        }
        let [method] = self.abstract_methods(c)[..] else { return None };
        Some(method)
    }

    /// Whether class `c`, and the first parent of a trait, have exactly one constructor applicable
    /// to no arguments, one of a repeated parameter too, or none (dotty's `samClass`); a private
    /// constructor of a Java class does not count.
    fn no_args_needed(&mut self, c: SymbolId) -> bool {
        if !self.takes_no_args(c) {
            return false;
        }
        if !self.u.symbol(c).flags.has(TRAIT) {
            return true;
        }
        let first = self.u.parents(c).first().and_then(|&p| self.u.class_symbol(p));
        first.is_none_or(|p| self.takes_no_args(p))
    }

    fn takes_no_args(&mut self, c: SymbolId) -> bool {
        self.complete(c);
        let ctors = self.u.decls_named(c, nme::CONSTRUCTOR);
        let mut applicable = 0;
        for &ctor in &ctors {
            self.complete(ctor);
            let info = self.u.info(ctor);
            let info = self.u.strip_poly(info);
            let Some((params, result)) = self.u.method(info).map(|m| (m.params.to_vec(), m.result)) else {
                continue;
            };
            let no_args = match params[..] {
                [] => true,
                [(_, p)] => self.repeated_elem(p).is_some(),
                _ => false,
            };
            let java_private = self.u.is_java_defined(ctor) && self.u.symbol(ctor).flags.has(PRIVATE);
            applicable += usize::from(no_args && self.u.method(result).is_none() && !java_private);
        }
        ctors.is_empty() || applicable == 1
    }

    /// The abstract term members of class `c` that do not match members of `Object`, but super
    /// accessors and inline methods (dotty's `possibleSamMethods`).
    fn abstract_methods(&mut self, c: SymbolId) -> Vec<SymbolId> {
        let mut names: Vec<String> = Vec::new();
        for base in self.u.linearization(c) {
            self.complete(base);
            for d in self.u.decls(base).unwrap_or_default() {
                let s = self.u.symbol(d);
                if matches!(s.kind, Kind::Def | Kind::Val)
                    && s.name != nme::CONSTRUCTOR
                    && !name_kinds::is_super_accessor(&s.name)
                    && !names.contains(&s.name)
                {
                    names.push(s.name.clone());
                }
            }
        }
        let object = self.u.defn().object;
        let any = self.u.defn().any;
        let site = crate::defn::type_ref(self.u, c);
        let mut out = Vec::new();
        for name in names {
            for m in self.class_members(c, &name) {
                let inline = self.u.symbol(m).kind == Kind::Def && self.u.symbol(m).flags.has(INLINE);
                if self.is_concrete(m) || self.u.is_type_symbol(m) || inline {
                    continue;
                }
                let mut in_object = self.class_members(object, &name);
                in_object.extend(self.class_members(any, &name));
                if !in_object.into_iter().any(|o| self.same_member(site, o, m)) {
                    out.push(m);
                }
            }
        }
        out
    }
}
