// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeHelpers.scala
//   compiler/src/dotty/tools/dotc/transform/Mixin.scala
//! The types generic signatures of members are made from (dotty's `getGenericSignature` and
//! `Mixin`'s `mixinGenericInfos`).

use super::Gen;
use super::descriptors::{descriptor, method_type};
use super::signatures::Member;
use names::name_kinds;
use tasty::tags::{ARTIFACT, FIELDaccessor, PRIVATE};
use tasty::{Erased, Kind, SymbolId, Type, TypeId};

/// A forwarder to a default method of a Java interface.
#[derive(Clone, Copy)]
struct JavaForwarded {
    /// The interface method.
    target: SymbolId,
    /// The forwarder's type seen from its class.
    info: TypeId,
}

impl Gen<'_, '_> {
    /// The generic signature of member `sym` of descriptor `desc` (dotty's `getGenericSignature`
    /// with `Mixin`'s `mixinGenericInfos`): none for a member of a private trait value or of a
    /// local class, nor for a mixin forwarder whose signature does not erase to `desc`; of a
    /// method whose context closures became parameter clauses, from its type before.
    pub fn generic_signature(&mut self, sym: SymbolId, desc: &str) -> Option<String> {
        let mixed = self.mixed_origin(sym);
        let java_forwarded = self.java_forwarded(sym);
        let accessed = self.l.super_accessed(sym).or_else(|| self.implemented_super_accessor(sym));
        let origin = mixed.or(java_forwarded.map(|f| f.target)).or(accessed).unwrap_or(sym);
        let class = self.l.u.symbol(sym).owner.unwrap_or(sym);
        let unflattened = self.l.unflattened_info(class, origin);
        let info = match (unflattened, java_forwarded) {
            (Some(info), _) => info,
            (None, Some(f)) => f.info,
            (None, None) => self.seen_from_owner(sym),
        };
        if self.of_private_trait_value(sym, mixed) || self.is_local(sym) || self.has_erased_info(sym) {
            return None;
        }

        let thrown = self.signature_thrown(sym);
        let member = self.signed_member(sym, origin);
        let sig = self.member_signature(member, info, desc, &thrown)?;
        let forwarder =
            self.l.mixed_in_from(sym).is_some() && !self.l.is_mixin_accessor(sym) || java_forwarded.is_some();
        if !forwarder {
            return Some(sig);
        }

        let declared = match unflattened {
            Some(_) => {
                let this = self.l.u.this_type(class);
                self.l.u.member_info(this, origin)
            }
            None => info,
        };
        match self.erases_as_declared(origin, declared, desc) {
            true => Some(sig),
            false => self.erased_signature(sym, desc, false),
        }
    }

    /// Whether type `info` of a forwarder to method `m`, seen from the forwarder's class, erases
    /// to the forwarder's descriptor `desc` (dotty's `mkMixinForwarderSym` and
    /// `getStaticForwarderGenericSignature`).
    pub fn erases_as_declared(&mut self, m: SymbolId, info: TypeId, desc: &str) -> bool {
        let language = self.l.u.erasure_language(m);
        let previous = self.l.u.set_erasure_language(language);
        let info = self.with_param_refs(info);
        let (params, result) = self.l.u.erased_method_type(info);
        self.l.u.set_erasure_language(previous);
        let result = match result {
            Erased::Unit if self.l.u.symbol(m).kind == Kind::Val => Erased::boxed_unit(),
            e => e,
        };
        let params: String = params.iter().map(descriptor).collect();
        method_type(&params, &descriptor(&result)) == desc
    }

    /// Replaces in method type `info` the references to its type parameters by symbol, as a method
    /// of TASTy has them, by parameter references, so that they erase to their bounds in `info`;
    /// higher-kinded ones stay.
    fn with_param_refs(&mut self, info: TypeId) -> TypeId {
        let mut params = Vec::new();
        let mut t = info;
        while let Type::Poly { binder, params: ps, result }
        | Type::Method { binder, params: ps, result, .. } = *self.l.u.ty(t)
        {
            if matches!(self.l.u.ty(t), Type::Poly { .. }) {
                for (i, (n, bounds)) in self.l.u.params_of(ps).to_vec().into_iter().enumerate() {
                    if self.l.u.lambda(bounds).is_none() {
                        params.push((self.l.u.name(n).to_owned(), binder, i as u32));
                    }
                }
            }
            t = result;
        }
        self.l.u.map_type(info, &mut |u, x| {
            let Type::Sym(_, s) = *u.ty(x) else { return None };
            let owner = u.symbol(s).owner?;
            if u.symbol(s).kind != Kind::TypeParam || u.symbol(owner).kind != Kind::Def {
                return None;
            }
            let &(_, b, i) = params.iter().find(|p| p.0 == u.symbol(s).name)?;
            Some(u.intern_type(Type::Param(b, i)))
        })
    }

    /// Builds the generic signature of member `sym` from its descriptor `desc` alone, for a member
    /// made after erasure without a type before it (dotty's `getGenericSignature` of an erased
    /// info): member classes of generic classes are selected from their owners, but for the
    /// receiver of a static trait method if `receiver` (its class's flattened reference); none for
    /// a member of a local class, as a bridge of an anonymous class.
    pub fn erased_signature(&mut self, sym: SymbolId, desc: &str, receiver: bool) -> Option<String> {
        if self.is_local(sym) {
            return None;
        }
        let parts = super::signatures::descriptor_parts(desc);
        let names: Vec<String> =
            parts.iter().filter(|p| p.1).map(|p| p.0[1..p.0.len() - 1].to_owned()).collect();
        let mut classes: Vec<Option<SymbolId>> = names.iter().map(|n| self.resolve_class(n)).collect();
        if let Some(first) = classes.first_mut().filter(|_| receiver) {
            *first = None;
        }
        let member = self.signed_member(sym, sym);
        super::signatures::erased_member(self.l.u, member, desc, &classes)
    }

    /// Determines the member signed for `sym` forwarding to `origin`: of an extension method
    /// (dotty's `ExtensionMethods`) also its value class.
    pub fn signed_member(&mut self, sym: SymbolId, origin: SymbolId) -> Member {
        let holder = self.l.annotations_holder(sym);
        let extension = holder != sym && self.l.mixed_in_from(sym).is_none();
        let extended = extension.then(|| self.l.u.symbol(holder).owner).flatten();
        let top = self.original_top(sym);
        Member { sym, origin, extended, top, forwarder: false }
    }

    /// Determines the top-level class `sym` is in before local classes were lifted (dotty's
    /// `topLevelClass` at erasure).
    pub fn original_top(&self, sym: SymbolId) -> SymbolId {
        let mut top = sym;
        while let Some(o) = self.l.original_owner(top).filter(|&o| self.l.u.symbol(o).kind != Kind::Package) {
            top = o;
        }
        top
    }

    /// Determines whether a term owns `sym` (`discovery::is_local`).
    pub fn is_local(&self, sym: SymbolId) -> bool {
        super::discovery::is_local(self.l, sym)
    }

    /// The forwarder `sym` is to a default method of a JDK interface its class implements, if it
    /// is one (dotty's `mkMixinForwarderSym`).
    fn java_forwarded(&mut self, sym: SymbolId) -> Option<JavaForwarded> {
        let target = self.l.jdk_forwarded_from(sym)?;
        let class = self.l.u.symbol(sym).owner?;
        let interface = self.l.u.symbol(target).owner?;
        let this = self.l.u.this_type(class);
        let info = self.l.u.info(sym);
        let info = self.l.u.as_seen_from(info, this, interface);
        Some(JavaForwarded { target, info })
    }

    /// Whether `sym`, copying trait member `mixed` if any, is of a private trait value: a copy of a
    /// private member or of an accessor whose name `Mixin` expanded, or a trait setter of one.
    fn of_private_trait_value(&self, sym: SymbolId, mixed: Option<SymbolId>) -> bool {
        let expanded = |n: &str| n.contains(name_kinds::EXPAND_SEPARATOR);
        let s = |m| self.l.u.symbol(m);
        let private = |m| s(m).flags.has(PRIVATE) || s(m).flags.has(FIELDaccessor) && expanded(&s(m).name);
        let setter = s(sym).name.split_once(name_kinds::TRAIT_SETTER_SEPARATOR);
        mixed.is_some_and(private) || setter.is_some_and(|(_, value)| expanded(value))
    }

    /// The member accessed by the super accessor of a trait of the unit that class method `sym`
    /// implements (dotty's `ResolveSuper`), whose type parameters its type may name.
    fn implemented_super_accessor(&mut self, sym: SymbolId) -> Option<SymbolId> {
        let s = self.l.u.symbol(sym);
        if s.kind != Kind::Def || !s.flags.has(ARTIFACT) || !s.name.contains(name_kinds::SUPER_PREFIX) {
            return None;
        }
        let (owner, name) = (s.owner?, s.name.clone());
        let bases = self.l.u.linearization(owner);
        let accessors: Vec<SymbolId> =
            bases.into_iter().skip(1).flat_map(|b| self.l.u.decls_named(b, &name)).collect();
        accessors.into_iter().find_map(|acc| self.l.super_accessed(acc))
    }

    /// The trait member mixin accessor or forwarder `sym` copies, or the field of a mixin getter
    /// its getter's.
    pub fn mixed_origin(&mut self, sym: SymbolId) -> Option<SymbolId> {
        if let Some(m) = self.l.mixed_in_from(sym) {
            return Some(m);
        }
        if self.l.u.symbol(sym).kind == Kind::Def {
            return None;
        }
        let (owner, name) = (self.l.u.symbol(sym).owner?, self.l.u.symbol(sym).name.clone());
        let mut getters = self.l.u.decls_named(owner, &name);
        if lower::derivable_name(&format!("{name}$")) == name {
            getters.extend(self.l.u.decls_named(owner, &format!("{name}$")));
        }
        getters.into_iter().find(|&g| g != sym).and_then(|g| self.l.mixed_in_from(g))
    }
}
