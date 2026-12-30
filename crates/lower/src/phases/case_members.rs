// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymUtils.scala
//   compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala
//! The members dotty's `SyntheticMembers` gives case classes and case objects, each unless the
//! class has one: `hashCode`, `equals` (not for objects), `toString`, `canEqual`,
//! `productArity`, `productPrefix`, `productElement`, `productElementName`.

use super::synthetic::{any_override_info, pickled_ref};
use super::value_members::hash_code_body as value_hash_code_body;
use crate::definitions::{CaseClasses, applied, type_ref};
use crate::symbols::has;
use crate::{Lower, Result};
use syntax::ast::Span;
use tasty::tags::{CASE, CASEaccessor, OVERRIDE, PRIVATE, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId, Type, TypeId};
use typer::tpd::{Mark, MatchKind, TNodeId, Tree};

/// The synthetic members of case class or object `class`, at `span`'s point.
pub fn case_members(l: &mut Lower, class: SymbolId, span: Span) -> Result<Vec<TNodeId>> {
    if !has(l.u, class, CASE) {
        return Ok(Vec::new());
    }
    let cc = l.case_classes()?;
    let module = l.u.is_module_class(class);
    let members = [
        cc.hash_code,
        cc.any_equals,
        cc.to_string,
        cc.can_equal,
        cc.product_arity,
        cc.product_prefix,
        cc.product_element,
        cc.product_element_name,
    ];
    let focus = Span::at(span.point());
    let mut out = Vec::new();
    let can_equal = existing_def(l, class, cc.can_equal);
    for sym in members {
        if module && sym == cc.any_equals || existing_def(l, class, sym).is_some() {
            continue;
        }
        let flags = Flags::default().with(SYNTHETIC).with(OVERRIDE);
        let info = any_override_info(l, sym);
        let mut locals = Vec::new();
        let (method, def) = l.method_like(class, sym, flags, info, focus, |l, args, _| {
            body(l, class, sym, args, can_equal, &mut locals, cc)
        })?;
        for local in locals {
            l.u.set_owner(local, method);
        }
        l.tpd.get_mut(def).span = Span::NONE;
        out.push(l.with_span(def, focus));
    }
    Ok(out)
}

/// The body of synthetic member `sym` of `class` with parameters `args`, `can_equal` the
/// `canEqual` the class has; the locals it defines go to `locals`.
fn body(
    l: &mut Lower,
    class: SymbolId,
    sym: SymbolId,
    args: &[TNodeId],
    can_equal: Option<SymbolId>,
    locals: &mut Vec<SymbolId>,
    cc: CaseClasses,
) -> TNodeId {
    let accessors = case_accessors(l, class);
    let own_name = own_name(l, class);
    match sym {
        _ if sym == cc.hash_code => match l.u.underlying(class) {
            Some(value) => value_hash_code_body(l, value, cc),
            None => l.hash_code_body(class, &accessors, &own_name, locals, cc),
        },
        _ if sym == cc.any_equals => l.equals_body(class, &accessors, args[0], can_equal, locals, cc),
        _ if sym == cc.to_string && l.u.is_module_class(class) => l.string_literal(&own_name),
        _ if sym == cc.to_string => {
            let tpe = pickled_ref(l, cc.runtime_to_string);
            let fun = l.build().ident(cc.runtime_to_string, tpe, Span::NONE);
            let fun = l.positioned(fun);
            let this = l.this(class, Span::NONE);
            let info = l.u.info(cc.runtime_to_string);
            let string = l.u.result_type(info);
            let apply = l.apply(fun, &[this], string, Span::NONE);
            l.positioned(apply)
        }
        _ if sym == cc.can_equal => {
            let tpe = unchecked_applied_ref(l, class);
            let test = l.is_instance(args[0], tpe);
            if let Tree::TypeApply { args, .. } = *l.tpd.tree(test) {
                let tpt = l.tpd.items(args)[0];
                l.tpd.mark(tpt, Mark::FreshType);
            }
            test
        }
        _ if sym == cc.product_arity => l.int_literal(accessors.len() as i32),
        _ if sym == cc.product_prefix => l.string_literal(&own_name),
        _ if sym == cc.product_element => {
            let scala2 = l.u.is_scala2(class);
            let elems: Vec<TNodeId> = (1..=accessors.len())
                .map(|i| {
                    let this = l.this(class, Span::NONE);
                    let sel = match scala2 {
                        true => vec![accessors[i - 1]],
                        false => l.u.decls_named(class, &format!("_{i}")),
                    };
                    let sel = sel.into_iter().find(|&s| l.u.symbol(s).kind.is_term()).expect("a selector");
                    let info = l.u.info(sel);
                    let result = l.u.result_type(info);
                    let select = l.select(this, sel, Span::NONE);
                    l.tpd.get_mut(select).tpe = Some(result);
                    select
                })
                .collect();
            index_match(l, args[0], elems, cc)
        }
        _ => {
            let names: Vec<String> = accessors.iter().map(|&a| l.u.symbol(a).name.clone()).collect();
            let names: Vec<TNodeId> = names.iter().map(|n| l.string_literal(n)).collect();
            index_match(l, args[0], names, cc)
        }
    }
}

/// `index match { case 0 => elems(0) ... case _ => throw new IndexOutOfBoundsException(index) }`.
fn index_match(l: &mut Lower, index: TNodeId, elems: Vec<TNodeId>, cc: CaseClasses) -> TNodeId {
    let mut cases = Vec::new();
    for (i, body) in elems.into_iter().enumerate() {
        let pat = l.int_literal(i as i32);
        cases.push(l.tpd.node(Tree::CaseDef { pat, guard: None, body }, Span::NONE, None, None));
    }
    let ioobe = pickled_ref(l, cc.ioobe);
    let tpt = l.type_tree(ioobe, Span::NONE);
    let new = l.tpd.node(Tree::New { tpt }, Span::NONE, Some(ioobe), None);
    let index_ref = l.copy_ident(index);
    l.tpd.mark_copy(index_ref, index);
    let error = l.call(new, cc.ioobe_ctor, &[index_ref]);
    l.tpd.get_mut(error).tpe = l.tpd.get(new).tpe;
    let throw = l.throw_(error);
    let int = l.u.class_ref(tasty::defn::INT);
    let pat = l.wildcard(int);
    cases.push(l.tpd.node(Tree::CaseDef { pat, guard: None, body: throw }, Span::NONE, None, None));
    let cases = l.tpd.list(&cases);
    let result = l.cases_lub(cases);
    let m = l.tpd.node(
        Tree::Match { selector: Some(index), cases, kind: MatchKind::Plain },
        Span::NONE,
        Some(result),
        None,
    );
    l.positioned(m)
}

/// `class` applied to its type parameters (dotty's `appliedRef`).
pub fn applied_ref(l: &mut Lower, class: SymbolId) -> TypeId {
    let params = l.u.type_params(class);
    match params.is_empty() {
        true => type_ref(l.u, class),
        false => {
            let args = params.into_iter().map(|p| type_ref(l.u, p)).collect();
            applied(l.u, class, args)
        }
    }
}

/// `class`'s `appliedRef @unchecked`.
pub fn unchecked_applied_ref(l: &mut Lower, class: SymbolId) -> TypeId {
    let tpe = applied_ref(l, class);
    let unchecked = l.u.class_ref(tasty::defn::UNCHECKED);
    l.u.intern_type(Type::Annotated(tpe, unchecked))
}

/// The values the parameters of case class `class` define, in order (dotty's `caseAccessors`).
pub fn case_accessors(l: &mut Lower, class: SymbolId) -> Vec<SymbolId> {
    let decls = l.u.decls(class).unwrap_or_default();
    let value = |l: &Lower, d| matches!(l.u.symbol(d).kind, Kind::Val | Kind::Param);
    decls.into_iter().filter(|&d| value(l, d) && has(l.u, d, CASEaccessor)).collect()
}

/// The name of `class` without the `$` of an object's class.
fn own_name(l: &Lower, class: SymbolId) -> String {
    let name = &l.u.symbol(class).name;
    tasty::module_name(name).unwrap_or(name).to_owned()
}

/// The implementation of `sym` other than `sym` that `class` has or inherits (dotty's
/// `existingDef`): the first concrete, not private method or value of its name and erased parameters, seen
/// from `class`, in its linearization that no abstract one of a subclass overrides, as
/// `def toString: String` in `abstract class Z extends A` does `A`'s; none if that is a
/// concrete `sym` of a parent. A `sym` of `class` itself is not counted.
pub fn existing_def(l: &mut Lower, class: SymbolId, sym: SymbolId) -> Option<SymbolId> {
    let name = l.u.symbol(sym).name.clone();
    let this = l.u.this_type(class);
    let params = l.u.erased_method(sym).0;
    let own = l.u.symbol(sym).owner == Some(class);
    let mut abstract_in = Vec::new();
    for base in l.u.linearization(class) {
        for other in l.u.decls_named(base, &name) {
            let s = l.u.symbol(other);
            let member = matches!(s.kind, Kind::Def | Kind::Val) && !s.flags.has(PRIVATE);
            if !member || other == sym && own || l.u.erased_member_params(this, other) != params {
                continue;
            }

            if !super::mixin::has_body(l, other) {
                abstract_in.push(base);
                continue;
            }
            if abstract_in.iter().any(|&a| l.u.derives_from(a, base)) {
                continue;
            }
            return (other != sym).then_some(other);
        }
    }
    None
}
