// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NameKinds.scala
//   compiler/src/dotty/tools/dotc/inlines/PrepareInlineable.scala
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala
//! The definitions of inline accessors: their class, name and forwarding body (dotty's
//! `hostForAccessorOf`, `InlineAccessorName`, `accessorDef`).

use super::super::Typer;
use super::Access;
use super::accessor_spans::accessor_span;
use super::accessor_types::Clause;
use super::forwarding::{accessor_params, applied_to_params, assigned_param, method_clauses};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::{name_kinds, nme};
use syntax::ast::flags as f;
use syntax::ast::modifiers::Modifiers;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Kind, SymbolId, Type, Universe};

/// Makes `def inline$m(ps): T = C.this.m(ps)` in class `host` for `access`, or
/// `def inline$m_=(x$0: T): Unit = C.this.m = x$0` for a setter; `None`, reported at `span`, if
/// a setter, a method with parameters or a nested or dependent context function type has a
/// context function result. A parameterless
/// member of a context function type is forwarded in a closure, `(x$0: A) ?=> C.this.m.apply(x$0)`
/// (dotty's `etaExpandCFT`), typed in `ctx`.
pub fn accessor_def(
    t: &mut Typer<'_>,
    host: SymbolId,
    access: Access,
    span: Span,
    ctx: Ctx,
) -> Option<NodeId> {
    let name = accessor_name(t.u, access, host);
    let accessed = access.member;
    t.complete(accessed);
    let mut info = t.u.info(accessed);
    if t.u.is_module(accessed)
        && let Some((prefix, _)) = t.u.sym_ref(info)
    {
        info = t.u.intern_type(Type::Sym(prefix, accessed));
    }
    let symbols = t.syms.param_clauses.get(&accessed).cloned().unwrap_or_default();
    let mut clauses = if access.setter { Vec::new() } else { method_clauses(t.u, &mut info, symbols) };
    let context_result = t.is_context_function_type(info);
    let value = t.u.by_name(info).unwrap_or(info);
    let plain = t.context_function_parts(value).is_some_and(|(_, r)| !t.is_context_function_type(r));
    if context_result && (access.setter || !clauses.is_empty() || !plain) {
        t.unsupported_at(span, "inline accessor of a context function result");
        return None;
    }
    let result = if access.setter {
        let params = vec![(t.u.intern_name(&name_kinds::synthetic_param(0)), info)];
        clauses.push(Clause { binder: None, params, syms: Vec::new(), flags: f::TERM_PARAM });
        crate::defn::type_ref(t.u, t.defn.unit)
    } else {
        t.u.by_name(info).unwrap_or(info)
    };

    let at = accessor_span(t, host, accessed, span);
    let mut target = accessed_ref(t, host, accessed, at);
    let mut rhs = t.ast.node(Tree::TypeTree);
    if context_result {
        target = t.eta_expand_cft(target, at, ctx);
        t.splice_owners.insert(rhs, ctx.owner);
    }
    t.splices.insert(rhs, target);
    let mut defs = Vec::new();
    for (i, clause) in clauses.iter().enumerate() {
        let params = accessor_params(t, &clauses[..=i]);
        defs.push(t.ast.list(&params));
        rhs = match access.setter {
            true => assigned_param(t, rhs, clause),
            false => applied_to_params(t, rhs, clause, at),
        };
    }

    let tpt = t.accessor_tpt(result, &clauses);
    let paramss = t.ast.clauses(&defs);
    let private = t.u.symbol(accessed).flags.has(tasty::tags::PRIVATE);
    let flags = f::SYNTHETIC.or(if private { f::FINAL } else { f::EMPTY });
    let mods = t.ast.mods(Modifiers::with_flags(flags));
    let name = TName { name: t.name(&name), is_type: false };
    let def = t.ast.node(Tree::DefDef { name, paramss, tpt, rhs: Some(rhs), mods });
    t.ast.with_span(def, at);
    Some(def)
}

/// A reference to `accessed` from the `this` of `host`: an identifier for a member of a
/// static object, for a member of an inherited class from a static object, or for a parameter
/// accessor outside traits, else a selection (dotty's `ref` and `prefixIsElidable`).
fn accessed_ref(t: &mut Typer<'_>, host: SymbolId, accessed: SymbolId, at: Span) -> TNodeId {
    let owner = t.u.symbol(accessed).owner.expect("a member");
    if t.u.is_static_owner(owner) {
        return t.member_ref(accessed, at);
    }
    let host_type = crate::defn::type_ref(t.u, host);
    let param = t.syms.flags.get(&accessed).is_some_and(|fl| fl.is_one_of(f::PARAM.or(f::PARAM_ACCESSOR)));
    if t.u.is_static_owner(host) || param && !t.u.is_trait(host) && !t.u.is_trait(owner) {
        let this = t.u.intern_type(Type::This(host_type));
        let tpe = t.u.intern_type(Type::Sym(Some(this), accessed));
        return t.build().ident(accessed, tpe, at);
    }
    let this = t.build().this(host_type, at);
    t.build().select(this, accessed, at)
}

/// Determines the class that hosts the accessor of `accessed` for a reference from `owner`:
/// the closest class around `owner` that has `accessed` as a member or is the companion of its
/// object, the top-level class around `owner` for a member of its package (dotty's
/// `hostForAccessorOf`); `None` if no class around `owner` sees `accessed`.
pub fn accessor_host(u: &mut Universe, accessed: SymbolId, owner: SymbolId) -> Option<SymbolId> {
    let target = u.symbol(accessed).owner?;
    let mut o = Some(owner);
    let mut top = None;
    while let Some(c) = o {
        if u.symbol(c).kind == Kind::Class {
            let companion = u.companion_module(c).and_then(|m| u.module_class(m));
            if u.derives_from(c, target) || companion == Some(target) {
                return Some(c);
            }
            top = Some(c);
        }
        if u.symbol(c).kind == Kind::Package {
            return (c == target).then_some(top).flatten();
        }
        o = u.symbol(c).owner;
    }
    None
}

/// The name of the accessor of `access` in class `host`: expanded by the class's name if it may
/// have subclasses (dotty's `accessorNameOf`).
fn accessor_name(u: &Universe, access: Access, host: SymbolId) -> String {
    let prefix = u.expanded_prefix(host);
    let base = name_kinds::inline_accessor(&u.symbol(access.member).name);
    let s = u.symbol(host);
    let extensible =
        !s.flags.has(tasty::tags::FINAL) && !u.is_module_class(host) && !s.name.starts_with(nme::ANON_CLASS);
    let name = if extensible { name_kinds::expanded(&prefix, &base) } else { base };
    if access.setter { format!("{name}_=") } else { name }
}
