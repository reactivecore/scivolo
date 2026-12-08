// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/SuperAccessors.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! The definitions of super accessors, without bodies (`DefDef(acc, EmptyTree)`).

use super::{Refusal, TreePickler};
use crate::defn::type_ref;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::Span;
use tasty::tags::{
    ANNOTATION, APPLY, ARTIFACT, DEFDEF, EMPTYCLAUSE, GIVEN, IMPLICIT, NEW, PARAM, SELECTin, SPLITCLAUSE,
    STRINGconst, TYPEPARAM,
};
use tasty::write::Name;
use tasty::{Binder, Flags, Kind, NameId, Symbol, SymbolId, Type, TypeId};

impl TreePickler<'_> {
    /// Super accessor `acc`, declared without a body, the types of its parameters and result with
    /// the annotation trees of its member's.
    pub fn super_accessor_def(&mut self, acc: SymbolId) -> Result<(), Refusal> {
        let mut member_tpts = self.accessor_tpts.get(&acc).cloned().unwrap_or_default().into_iter();
        self.defs.entry(acc).or_insert(None);
        self.register_def(acc);
        let name = self.accessor_name(acc).ok_or("a super accessor without a name")?;
        let info = self.u.info(acc);
        let (span, member) = self.accessor_spans.get(&acc).copied().unwrap_or((Span::NONE, Span::NONE));
        self.synthetic_here(span, None);
        self.accessor_class = self.u.symbol(acc).owner;
        if let (Some(class), Some(&owner)) = (self.accessor_class, self.accessor_owners.get(&acc)) {
            let this_ = type_ref(self.u, class);
            self.accessor_seen = Some((self.u.intern_type(Type::This(this_)), owner));
        }
        let pickled = self.accessor_def(acc, &name, info, (span, member), &mut member_tpts);
        (self.accessor_class, self.accessor_seen) = (None, None);
        pickled
    }

    /// The `DEFDEF` of super accessor `acc` named `name` of type `info`, at `spans` (its own and
    /// its member's point), its types taking the annotation trees of `member_tpts`.
    fn accessor_def(
        &mut self,
        acc: SymbolId,
        name: &Name,
        info: TypeId,
        (span, member): (Span, Span),
        member_tpts: &mut dyn Iterator<Item = Vec<TNodeId>>,
    ) -> Result<(), Refusal> {
        self.with_length(DEFDEF, &mut |p| {
            p.name(name);
            let mut t = p.accessor_type_params(acc, info, span)?;
            let mut term_before = false;
            while let Some((binder, params, result, implicit, contextual)) =
                p.u.method(t).map(|m| (m.binder, m.params.to_vec(), m.result, m.implicit, m.contextual))
            {
                let modifier = if contextual { Some(GIVEN) } else { implicit.then_some(IMPLICIT) };
                if params.is_empty() {
                    p.byte(EMPTYCLAUSE);
                } else if term_before {
                    p.byte(SPLITCLAUSE);
                }
                let syms = p.accessor_params(acc, binder, Kind::Param, &params);
                for (&(name, tpe), s) in params.iter().zip(syms) {
                    let tpts = member_tpts.next().unwrap_or_default();
                    p.synthetic_here(span, None);
                    p.register_def(s);
                    p.with_length(PARAM, &mut |p| {
                        let name = Name::utf8(p.u.name(name));
                        p.name(&name);
                        p.synthetic_here(span, None);
                        p.with_member_tpts(tpts.clone(), &mut |p| p.ty(tpe, false))?;
                        modifier.into_iter().for_each(|m| p.byte(m));
                        Ok(())
                    })?;
                }
                (t, term_before) = (result, !params.is_empty());
            }
            if p.u.poly(t).is_some() {
                return Err("a super call of a method with type parameters after its parameters".into());
            }
            let tpt = p.synthetic.len();
            p.synthetic_here(span, None);
            let tpts = member_tpts.next().unwrap_or_default();
            p.with_member_tpts(tpts, &mut |p| p.ty(t, false))?;
            p.byte(ARTIFACT);
            if let Some(target) = p.u.symbol(acc).target.clone() {
                p.target_name_annotation(&target, member)?;
            }
            if tpt < p.synthetic.len() {
                let entry = p.synthetic.remove(tpt);
                p.synthetic.push(entry);
            }
            Ok(())
        })
    }

    /// The annotation `@targetName(target)` (dotty's `deriveTargetNameAnnotation`), its type and
    /// argument at the point of `member`'s definition.
    fn target_name_annotation(&mut self, target: &str, member: Span) -> Result<(), Refusal> {
        let class = self.u.package("scala.annotation").and_then(|p| self.u.decl(p, "targetName").ok());
        let class = class.and_then(|d| d.into_iter().find(|&c| self.u.is_class(c)));
        let class = class.ok_or("a target name without the class targetName")?;
        let init = self.u.decl(class, nme::CONSTRUCTOR).ok().and_then(|d| d.first().copied());
        let init = init.ok_or("a target name without the constructor of targetName")?;
        let class = type_ref(self.u, class);
        self.with_length(ANNOTATION, &mut |p| {
            p.ty(class, false)?;
            p.with_length(APPLY, &mut |p| {
                p.with_length(SELECTin, &mut |p| {
                    p.signed_name(init, true)?;
                    p.byte(NEW);
                    p.synthetic_here(member, None);
                    p.ty(class, false)?;
                    p.ty(class, false)
                })?;
                p.synthetic_here(member, None);
                p.byte(STRINGconst);
                p.name(&Name::utf8(target));
                Ok(())
            })
        })
    }

    /// The type parameters of super accessor `acc` of type `info`, a type parameter for each of
    /// a polymorphic type's (dotty's `polyDefDef`), at `span`; and the method type they are of.
    fn accessor_type_params(&mut self, acc: SymbolId, info: TypeId, span: Span) -> Result<TypeId, Refusal> {
        let Some((binder, params, result)) =
            self.u.poly(info).map(|b| (b.binder, b.params.to_vec(), b.result))
        else {
            return Ok(info);
        };
        let syms = self.accessor_params(acc, binder, Kind::TypeParam, &params);
        for (s, (name, bounds)) in syms.into_iter().zip(params) {
            self.synthetic_here(span, None);
            self.register_def(s);
            self.with_length(TYPEPARAM, &mut |p| {
                let name = Name::utf8(p.u.name(name));
                p.name(&name);
                p.synthetic_here(span, None);
                p.ty(bounds, false)
            })?;
        }
        Ok(result)
    }

    /// Defines a parameter of kind `kind` of super accessor `acc` for each of `params`, the
    /// parameters of `binder`, which then refer to them.
    fn accessor_params(
        &mut self,
        acc: SymbolId,
        binder: Binder,
        kind: Kind,
        params: &[(NameId, TypeId)],
    ) -> Vec<SymbolId> {
        let mut syms = Vec::new();
        for &(name, _) in params {
            let symbol = Symbol {
                name: self.u.name(name).to_owned(),
                kind,
                owner: None,
                flags: Flags::default(),
                target: None,
                is_extern: false,
                name_kind: tasty::NameKind::Simple,
                decls: Vec::new(),
                tree: None,
            };
            let s = self.u.define(symbol);
            self.u.set_owner(s, acc);
            self.defs.insert(s, None);
            syms.push(s);
        }
        self.method_binders.insert(binder, syms.clone());
        syms
    }
}
