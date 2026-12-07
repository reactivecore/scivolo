// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/transform/FirstTransform.scala
//! The constant folding of dotty's `FirstTransform`: a pure reference to a value of constant
//! type, and a pure block of constant type, becomes the constant; a conditional on a constant
//! its branch.
#![allow(non_upper_case_globals)]

use super::getters::is_constant_value;
use super::module_purity::is_pure_value;
use super::walk::walk_class_up;
use crate::Lower;
use crate::symbols::has;
use rustc_hash::FxHashSet;
use std::ops::ControlFlow;
use syntax::ast::constant::Constant;
use tasty::tags::{
    BYTEconst, CHARconst, CLASSconst, DOUBLEconst, FALSEconst, FLOATconst, INLINE, INTconst, LAZY, LONGconst,
    MUTABLE, OPAQUE, SHORTconst, STRINGconst, TRUEconst,
};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};
use typer::tpd::{TNodeId, Tree, Walk};

/// How many references `term_ref_underlying` looks through.
const MAX_REFS: u32 = 64;

/// Folds the references to values of constant type and the constant blocks in class definition
/// `td`, inner trees first; `inits` are the unit's objects with initialization code.
pub fn transform(l: &mut Lower, td: TNodeId, inits: &FxHashSet<SymbolId>) {
    let assigned: FxHashSet<TNodeId> = super::walk::subtrees(l.tpd, td)
        .into_iter()
        .filter_map(|t| match *l.tpd.tree(t) {
            Tree::Assign { lhs, .. } => Some(lhs),
            _ => None,
        })
        .collect();
    walk_class_up(l, td, &mut |_, _, _| Walk::Children, &mut |l, t, _| {
        if let Tree::NamedArg { arg, .. } = *l.tpd.tree(t) {
            l.copy_node(t, arg);
            l.was_named_args.insert(t);
        }
        super::fold_condition::fold(l, t);
        if !assigned.contains(&t) {
            const_to_literal(l, t, inits);
        }
        if let Tree::If { cond, thenp, elsep, .. } = *l.tpd.tree(t)
            && let Tree::Literal { value: Constant::Boolean(c) } = *l.tpd.tree(cond)
        {
            l.copy_node(t, if c { thenp } else { elsep });
        }
        ControlFlow::Continue(())
    });
}

/// Makes `t` a literal if it is a pure path to a value of constant type, the path through
/// objects without `inits` unless the value is `final`, or a block of constant type with only a
/// constant.
fn const_to_literal(l: &mut Lower, t: TNodeId, inits: &FxHashSet<SymbolId>) {
    if let Some(tpe) = class_of_arg(l, t) {
        let node = l.tpd.get_mut(t);
        node.tree = Tree::ClassLiteral { tpe };
        node.sym = None;
        return;
    }
    if super::get_class::fold(l, t, inits) {
        return;
    }
    if is_constant_op(l, t, inits)
        && let Some(lit) = literal(l.u, l.tpd.tpe(t))
    {
        l.tpd.get_mut(t).tree = lit;
        l.tpd.get_mut(t).sym = None;
        return;
    }
    if is_constant_block(l, t) {
        let tpe = match *l.u.ty(l.tpd.tpe(t)) {
            Type::Sym(_, s) if l.u.symbol(s).kind == Kind::Val => l.u.info(s),
            _ => l.tpd.tpe(t),
        };
        if let Some(lit) = literal(l.u, tpe) {
            let node = l.tpd.get_mut(t);
            node.tree = lit;
            return;
        }
    }
    let Some(s) = l.tpd.sym(t).filter(|_| is_pure(l, t)) else { return };
    if !is_constant_value(l, s) && !has(l.u, s, INLINE) && through(l, t, inits) {
        return;
    }
    let info = term_ref_underlying(l, l.tpd.tpe(t));
    let Some(lit) = literal(l.u, info) else { return };
    let node = l.tpd.get_mut(t);
    node.tree = lit;
    node.tpe = Some(info);
    node.sym = None;
}

/// `t` with references to terms and by-name types replaced by their underlying types, as seen
/// from their prefixes (dotty's `widenTermRefExpr`).
fn term_ref_underlying(l: &mut Lower, mut t: TypeId) -> TypeId {
    for _ in 0..MAX_REFS {
        let next = match *l.u.ty(t) {
            Type::ByName(r) => Some(r),
            Type::TermRef(..) => l.u.widen_once(t).map(|w| seen_class_constant(l, t, w)),
            Type::Sym(_, s) if !l.u.is_type_symbol(s) => {
                l.u.widen_once(t).map(|w| seen_class_constant(l, t, w))
            }
            _ => None,
        };
        let Some(next) = next else { return t };
        t = next;
    }
    t
}

/// `w`, the underlying type of member reference `r`; `Class[T]` instead of `classOf[T]` if `T`
/// mentions the `this` of a class, `r`'s prefix is no `this` and the member's owner needs
/// `asSeenFrom` (not static, or seeing opaque types), so that seeing `T` from the prefix changes
/// `T` (dotty's `TypeMap` of a class `ConstantType` in `asSeenFrom`).
fn seen_class_constant(l: &mut Lower, r: TypeId, w: TypeId) -> TypeId {
    let Type::Constant(CLASSconst, bits) = *l.u.ty(w) else { return w };
    let (prefix, member) = match *l.u.ty(r) {
        Type::Sym(Some(prefix), s) => (prefix, Some(s)),
        Type::TermRef(prefix, _) => (prefix, l.u.resolve_ref(r)),
        _ => return w,
    };
    let Some(owner) = member.and_then(|s| l.u.symbol(s).owner) else { return w };
    let opaques = has(l.u, owner, OPAQUE) || l.u.sees_opaques(owner);
    let seen_as_is = l.u.is_static_owner(owner) && !opaques;
    if seen_as_is || matches!(l.u.ty(prefix), Type::This(_)) {
        return w;
    }
    let mut class_this = false;
    l.u.map_type(TypeId(bits as u32), &mut |u, x| {
        if let Type::This(c) = *u.ty(x) {
            class_this |= u.class_symbol(c).is_some_and(|c| u.symbol(c).kind == Kind::Class);
        }
        None
    });
    match class_this {
        true => l.u.widen_once(w).unwrap_or(w),
        false => w,
    }
}

/// `C` if `t` is `classOf[C]`.
fn class_of_arg(l: &Lower, t: TNodeId) -> Option<TypeId> {
    let Tree::TypeApply { fun, args } = *l.tpd.tree(t) else { return None };
    let &[arg] = l.tpd.items(args) else { return None };
    l.tpd.sym(fun).is_some_and(|s| super::adapt::is_class_of(l, s)).then(|| l.tpd.tpe(arg))
}

/// Whether path `t` selects through one of objects `inits`.
pub fn through(l: &Lower, t: TNodeId, inits: &FxHashSet<SymbolId>) -> bool {
    let Tree::Select { qualifier, .. } = *l.tpd.tree(t) else { return false };
    l.tpd.sym(qualifier).is_some_and(|q| inits.contains(&q)) || through(l, qualifier, inits)
}

/// Whether `t` is an operation known to be pure on literals and pure paths, not through objects
/// `inits` (dotty's `isPureApply` for a constant type).
fn is_constant_op(l: &Lower, t: TNodeId, inits: &FxHashSet<SymbolId>) -> bool {
    let operand = |mut a: TNodeId| {
        while let Tree::Typed { expr, .. } = *l.tpd.tree(a) {
            a = expr;
        }
        is_literal(l, a) || is_pure(l, a) && !through(l, a, inits)
    };
    let (fun, args) = match *l.tpd.tree(t) {
        Tree::Apply { fun, args } => (fun, l.tpd.items(args).to_vec()),
        Tree::Select { .. } => (t, Vec::new()),
        _ => return false,
    };
    let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { return false };
    let known = l.tpd.sym(fun).is_some_and(|m| l.u.is_known_pure_op(m));
    known && operand(qualifier) && args.into_iter().all(operand)
}

/// Whether `t` is a block of pure definitions ending in a literal (dotty's `isIdempotentExpr`
/// with `statPurity`).
fn is_constant_block(l: &Lower, t: TNodeId) -> bool {
    let Tree::Block { stats, expr } = *l.tpd.tree(t) else { return false };
    let pure_stat = |&s: &TNodeId| match *l.tpd.tree(s) {
        Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Import { .. } => true,
        Tree::ValDef { rhs, .. } => {
            let mutable = l.tpd.sym(s).is_some_and(|v| has(l.u, v, MUTABLE) || has(l.u, v, LAZY));
            !mutable && rhs.is_some_and(|r| is_pure_value(l, r))
        }
        _ => false,
    };
    l.tpd.items(stats).iter().all(pure_stat) && matches!(l.tpd.tree(expr), Tree::Literal { .. })
}

/// Whether parameter `s` is by-name, its type known.
pub fn is_by_name(l: &Lower, s: tasty::SymbolId) -> bool {
    l.u.known_info(s).is_some_and(|t| l.u.by_name(t).is_some())
}

/// `is_pure` before `ElimByName`: a reference to a by-name parameter evaluates it.
pub fn is_pure_with_by_name(l: &Lower, t: TNodeId) -> bool {
    let mut path = t;
    loop {
        if l.tpd.sym(path).is_some_and(|s| is_by_name(l, s)) {
            return false;
        }
        match *l.tpd.tree(path) {
            Tree::Select { qualifier, .. } => path = qualifier,
            _ => return is_pure(l, t),
        }
    }
}

pub fn is_literal(l: &Lower, t: TNodeId) -> bool {
    matches!(l.tpd.tree(t), Tree::Literal { .. } | Tree::ClassLiteral { .. })
}

/// Whether evaluating `t` has no effect (dotty's `isPureExpr` for paths): `this`, a package, an
/// object, a parameter or a stable value, through stable selections.
pub fn is_pure(l: &Lower, t: TNodeId) -> bool {
    let stable = |s| {
        let sym = l.u.symbol(s);
        l.u.is_module(s)
            || matches!(sym.kind, Kind::Param | Kind::Package)
            || (sym.kind == Kind::Val && !has(l.u, s, LAZY) && !has(l.u, s, MUTABLE))
    };
    match *l.tpd.tree(t) {
        Tree::This { .. } => true,
        Tree::Ident { .. } => l.tpd.sym(t).is_some_and(stable),
        Tree::Select { qualifier, .. } => l.tpd.sym(t).is_some_and(stable) && is_pure(l, qualifier),
        _ => false,
    }
}

/// The literal of constant type `t`, if the syntax has one for it.
pub fn literal(u: &Universe, t: TypeId) -> Option<Tree> {
    if let Type::Constant(CLASSconst, bits) = *u.ty(t) {
        return Some(Tree::ClassLiteral { tpe: TypeId(bits as u32) });
    }
    Some(Tree::Literal { value: constant(u, t)? })
}

/// The constant of constant type `t`, if the syntax has one for it.
fn constant(u: &Universe, t: TypeId) -> Option<Constant> {
    Some(match *u.ty(t) {
        Type::Constant(TRUEconst, _) => Constant::Boolean(true),
        Type::Constant(FALSEconst, _) => Constant::Boolean(false),
        Type::Constant(BYTEconst, b) => Constant::Byte(b as i8),
        Type::Constant(SHORTconst, b) => Constant::Short(b as i16),
        Type::Constant(CHARconst, b) => Constant::Char(b as u16),
        Type::Constant(INTconst, b) => Constant::Int(b as i32),
        Type::Constant(LONGconst, b) => Constant::Long(b),
        Type::Constant(FLOATconst, b) => Constant::Float(f32::from_bits(b as u32)),
        Type::Constant(DOUBLEconst, b) => Constant::Double(f64::from_bits(b as u64)),
        Type::Str(_) | Type::Constant(STRINGconst, _) => Constant::String(u.str_constant(t)?),
        _ => return None,
    })
}

/// The constant value of constant `final` value `s`, as a literal tree at `span`.
pub fn literal_of(l: &mut Lower, s: tasty::SymbolId, span: syntax::ast::Span) -> Option<TNodeId> {
    let info = l.u.info(s);
    let lit = literal(l.u, info)?;
    Some(l.tpd.node(lit, span, Some(info), None))
}
