// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ContextOps.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! Self definitions of classes, `self =>` and `this: S =>` (dotty's `selfInfo` in
//! `completeConstructor`, `ClassInfo.givenSelfType`).

use super::Typer;
use super::capture_types::is_retains_like;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Span, Tree};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Determines the context the self definition of class `cls` is typed in: of an object, the
    /// context `ctx` around it, where its type `O.type` refers to the object from outside (dotty's
    /// `ctx.outer` in `typedClassDef`); else the class's context `cctx`.
    pub fn self_def_ctx(&self, cls: SymbolId, ctx: Ctx, cctx: Ctx) -> Ctx {
        if self.u.is_module_class(cls) { ctx } else { cctx }
    }

    /// Defines the self symbol of class `cls` from self definition `s`, its type left to
    /// `ensure_self` in context `cctx`.
    pub fn complete_self(&mut self, cls: SymbolId, s: NodeId, cctx: Ctx) {
        let Tree::ValDef { name, .. } = *self.ast.tree(s) else { return };
        let text = self.text(name.name).to_owned();
        let sym = self.syms.define(self.u, &text, Kind::Val, cls, f::PRIVATE.or(f::LOCAL));
        self.u.unenter(sym);
        self.syms.by_tree.insert(s, sym);
        self.syms.selves.insert(cls, sym);
        self.syms.pending_selves.insert(cls, (s, cctx));
    }

    /// Types the self type of class `cls` if still pending and records it as its given self type
    /// unless the class type conforms to it.
    pub fn ensure_self(&mut self, cls: SymbolId) {
        let Some((s, cctx)) = self.syms.pending_selves.remove(&cls) else { return };
        let Tree::ValDef { tpt, .. } = *self.ast.tree(s) else { return };
        let sctx = self.self_ctx(s, cctx);
        let typed = self.in_file_of(s, |t| t.typed_type(tpt, sctx));
        self.typed_ahead(tpt, typed, sctx);
        let tpe = self.tpd.tpe(typed);
        self.u.set_info(self.syms.by_tree[&s], tpe);
        let applied = self.u.this_type(cls);
        if !self.u.is_module_class(cls) && !self.u.is_subtype(applied, tpe) {
            self.u.set_self_type(cls, tpe);
        }
    }

    /// Self definition `s`, its type tree typed ahead in the class's context `cctx`; a type the
    /// source leaves out is an inferred one.
    pub fn typed_self(&mut self, s: NodeId, cctx: Ctx) -> TNodeId {
        let Tree::ValDef { name, tpt, .. } = *self.ast.tree(s) else { unreachable!("a self definition") };
        let sctx = self.self_ctx(s, cctx);
        let typed = match self.ready(tpt, sctx) {
            Some(t) => t,
            None => self.typed_type(tpt, sctx),
        };
        let span = self.ast.span(tpt);
        let singleton = matches!(self.ast.tree(tpt), Tree::SingletonTypeTree { .. });
        let tpt = match span.start() == span.end() && !singleton {
            true => {
                let tpe = self.tpd.tpe(typed);
                self.type_tree(tpe, span, true)
            }
            false => typed,
        };
        let sym = self.syms.by_tree.get(&s).copied();
        self.tpd.node(T::ValDef { name, tpt, rhs: None }, self.ast.span(s), None, sym)
    }

    /// The context of self definition `s`'s type: `cctx`, owned by the self if it is the class's
    /// context.
    fn self_ctx(&self, s: NodeId, cctx: Ctx) -> Ctx {
        let Some(&owner) = self.syms.by_tree.get(&s) else { return cctx };
        match self.u.symbol(owner).owner == Some(cctx.owner) {
            true => Ctx { owner, ..cctx },
            false => cctx,
        }
    }

    /// Reports an error at `at` if the self type of class `cls` does not conform to a parent's
    /// given self type seen from `cls`; refuses the class if that type still mentions the
    /// parent's `this` or type members (dotty's `checkSelfAgainstParents`).
    pub fn check_parent_selves(&mut self, cls: SymbolId, at: Span) -> Result<(), &'static str> {
        let own = self.u.self_type(cls);
        let class = crate::defn::type_ref(self.u, cls);
        let this = self.u.intern_type(Type::This(class));
        for p in self.u.parents(cls) {
            let Some(pc) = self.u.class_symbol(p) else { continue };
            self.ensure_self(pc);
            let Some(s) = self.u.given_self_type(pc) else { continue };
            let s = self.u.as_seen_from(s, this, pc);
            let mut own_parts = false;
            self.u.map_type(s, &mut |u, part| {
                own_parts |= match *u.ty(part) {
                    Type::This(c) => u.class_symbol(c) == Some(pc),
                    Type::Sym(_, t) => u.is_type_symbol(t) && u.symbol(t).owner == Some(pc),
                    _ => false,
                };
                None
            });
            let module = self.u.is_module_class(cls).then(|| self.u.source_module(cls)).flatten();
            let own_module = self.u.sym_of(s).is_some_and(|m| Some(m) == module);
            if own_parts {
                return Err("class not conforming to a parent's self type");
            }
            self.complete_named_type_members(own, s);
            let outer = self.u.set_checks_bounds_or_self_type(true);
            let conforms = self.u.is_subtype(own, s);
            self.u.set_checks_bounds_or_self_type(outer);
            if !own_module && !conforms {
                if self.u.symbol(cls).name == nme::ANON_CLASS || module.is_some() {
                    return Err("anonymous class or object not conforming to a parent's self type");
                }
                let (own_s, s) = (self.u.show_user(own), self.u.show_user(s));
                let (c, p) = (self.syms.described(self.u, cls), self.syms.described(self.u, pc));
                let msg = format!(
                    "illegal inheritance: self type {own_s} of {c} does not conform to self type {s}\nof parent {p}"
                );
                crate::inlining::Host::error(self, at, msg);
            }
        }
        Ok(())
    }

    /// The type a definition infers from `this` type `t` of class type `c`: `t` for an object, the
    /// self type for a class with a given one, else `c` applied to its type parameters (dotty's
    /// `ThisType.underlying`, `ClassInfo.selfType`).
    pub fn widened_this(&mut self, t: TypeId, c: TypeId) -> TypeId {
        let Some(k) = self.u.class_symbol(c) else { return c };
        if self.u.is_module_class(k) {
            return t;
        }
        self.ensure_self(k);
        let applied = match self.u.given_self_type(k) {
            Some(_) => return self.u.self_type(k),
            None if self.u.type_params(k).is_empty() => c,
            None => self.u.this_type(k),
        };
        self.with_self_captures(k, applied)
    }

    /// Class type `applied` of class `k`, in a capture-checked file with the capture set of `k`'s
    /// self type `S^{cs}` as `(S & applied)^{cs}` (dotty's `ClassInfo.selfType`).
    fn with_self_captures(&mut self, k: SymbolId, applied: TypeId) -> TypeId {
        let Some(&s) = self.syms.selves.get(&k).filter(|_| self.u.keeps_captures) else { return applied };
        let info = self.u.info(s);
        let Some((given, annot)) = self.u.annotated(info).filter(|&(_, a)| is_retains_like(self.u, a)) else {
            return applied;
        };
        let same = self.u.is_subtype(given, applied) && self.u.is_subtype(applied, given);
        let parent = match same {
            true => applied,
            false => self.u.intern_type(Type::And(given, applied)),
        };
        self.u.intern_type(Type::Annotated(parent, annot))
    }

    /// Refuses member `sym` selected through `prefix`, not a `this` or `super`, if its info refers
    /// through its owner's `this` to a self-type member that neither the owner nor `prefix` has.
    pub fn check_self_members(&mut self, sym: SymbolId, prefix: Option<TypeId>) -> Result<(), &'static str> {
        let (Some(prefix), Some(owner)) = (prefix, self.u.symbol(sym).owner) else { return Ok(()) };
        self.ensure_self(owner);
        let inside = self.u.this_of(prefix).is_some() || matches!(self.u.ty(prefix), Type::Super(..));
        if self.u.given_self_type(owner).is_none() || inside {
            return Ok(());
        }
        self.complete(sym);
        let info = self.u.info(sym);
        let mut parts = Vec::new();
        self.u.map_type(info, &mut |u, part| {
            if let Some((Some(q), s)) = u.sym_ref(part)
                && let Some(c) = u.this_of(q)
            {
                parts.push((c, s));
            }
            None
        });
        for (c, s) in parts {
            let inherited = self.u.symbol(s).owner.is_none_or(|o| self.u.derives_from(owner, o));
            if self.u.class_symbol(c) == Some(owner) && !inherited && !self.is_member_of(s, prefix) {
                return Err("member of a self type seen from outside its class");
            }
        }
        Ok(())
    }

    /// Whether `sym` is a member of `prefix`, as `Tree` of `tpd` for its parent's self type.
    fn is_member_of(&mut self, sym: SymbolId, prefix: TypeId) -> bool {
        let name = self.u.symbol(sym).name.clone();
        self.type_members(prefix, &name).contains(&sym)
    }

    /// The type parameter `name` of class `cls` with a given self type whose members named `name`
    /// are type parameters of other classes, which `cls.this` cannot access (dotty's `isHidden`
    /// in `Denotation.meet`).
    pub fn own_type_param_over_self(&mut self, cls: SymbolId, name: &str) -> Vec<SymbolId> {
        let Some(given) = self.u.given_self_type(cls) else { return Vec::new() };
        let own: Vec<SymbolId> = self.u.decls_named(cls, name);
        let own: Vec<SymbolId> =
            own.into_iter().filter(|&p| self.u.symbol(p).kind == Kind::TypeParam).collect();
        if own.is_empty() {
            return own;
        }
        let others = self.type_members(given, name);
        let hidden = |u: &tasty::Universe, s: SymbolId| {
            let o = u.symbol(s).owner;
            u.symbol(s).kind == Kind::TypeParam
                && o != Some(cls)
                && o.is_some_and(|o| u.symbol(o).kind == Kind::Class)
        };
        if others.iter().all(|&s| hidden(self.u, s)) { own } else { Vec::new() }
    }

    /// The self symbol of class `cls` if `name` names it (dotty's `denotNamed` in `inClassContext`).
    pub fn self_named(&self, cls: SymbolId, name: &str) -> Option<SymbolId> {
        let named = |s: &SymbolId| self.u.symbol(*s).name == name && name != nme::WILDCARD;
        self.syms.selves.get(&cls).copied().filter(named)
    }

    /// A reference to the self of the class owning self symbol `sym`: an identifier of the class
    /// typed `C.this`.
    pub fn self_ref(&mut self, id: NodeId, name: syntax::ast::TName, sym: SymbolId) -> TNodeId {
        let cls = self.u.symbol(sym).owner.expect("a class owns its self");
        let class = crate::defn::type_ref(self.u, cls);
        let tpe = self.u.intern_type(Type::This(class));
        self.tpd.node(T::Ident { name }, self.ast.span(id), Some(tpe), Some(cls))
    }
}
