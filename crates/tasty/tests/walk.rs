mod support;

use support::{named_type, stdlib};
use tasty::approx::{Approx, map_over};
use tasty::{ANY, NOTHING, Type, TypeId, Universe, VarId};

/// Types of every kind that has parts, over `Nothing`, `Any` and a type variable.
fn composites(u: &mut Universe) -> Vec<TypeId> {
    let (a, b) = (NOTHING, ANY);
    let var = u.intern_type(Type::Var(VarId(0)));
    let name = u.intern_name("x");
    let (binder, list) = (u.fresh_binder(), named_type(u, "scala.collection.immutable.List"));
    let Type::Sym(_, class) = *u.ty(list) else { panic!("no class") };
    let params = u.intern_params(&[(name, a), (name, var)]);
    let case = u.intern_type(Type::MatchCase(a, b));
    let kinds = [
        Type::TypeRef(var, name),
        Type::TermRef(var, name),
        Type::Sym(Some(var), class),
        Type::This(list),
        Type::Super(a, b),
        Type::Alias(var),
        Type::Bounds(a, b),
        Type::Bounds(var, var),
        Type::And(a, var),
        Type::Or(a, var, true),
        Type::Annotated(var, list),
        Type::Flexible(list),
        Type::ByName(var),
        Type::Refined(a, name, b),
        Type::Rec(binder, var),
        Type::Method { binder, params, result: b, implicit: false, contextual: false },
        Type::Poly { binder, params, result: b },
        Type::Lambda { binder, params, result: b },
        Type::Lambda { binder, params, result: case },
        Type::MatchCase(a, var),
        Type::Skolem(binder, var),
        Type::Wildcard(Some(var)),
    ];
    let mut out: Vec<TypeId> = kinds.into_iter().map(|k| u.intern_type(k)).collect();
    out.push(u.intern_applied(list, &[var]));
    out.push(u.intern_match(a, var, &[case, b]));
    out
}

#[test]
fn the_parts_of_a_type_are_those_map_type_visits() {
    let Some(mut u) = stdlib() else { return };
    for t in composites(&mut u) {
        let (mut visited, mut root) = (Vec::new(), true);
        u.map_type(t, &mut |_, x| {
            if !std::mem::take(&mut root) {
                visited.push(x);
                return Some(x);
            }
            None
        });
        assert!(!visited.is_empty(), "{}", u.show(t));
        assert_eq!(u.parts(t).collect::<Vec<_>>(), visited, "{}", u.show(t));
    }
}

#[test]
fn parts_are_searched_at_any_depth() {
    let Some(mut u) = stdlib() else { return };
    let list = named_type(&mut u, "scala.collection.immutable.List");
    let var = u.intern_type(Type::Var(VarId(0)));
    let alias = u.intern_type(Type::Alias(var));
    let name = u.intern_name("T");
    let refined = u.intern_type(Type::Refined(ANY, name, alias));
    let (open, closed) = (u.intern_applied(list, &[refined]), u.intern_applied(list, &[ANY]));
    assert!(u.has_var(open) && !u.has_var(closed));
    assert!(u.any_part_mut(open, &mut |u, x| u.class_symbol(x).is_some() && x == list));
}

#[test]
fn a_lambda_parameter_in_bounds_of_one_type_is_invariant() {
    let Some(mut u) = stdlib() else { return };
    let list = named_type(&mut u, "scala.collection.immutable.List");
    let (x, t) = (u.intern_name("X"), u.intern_name("T"));
    let binder = u.fresh_binder();
    let param = u.intern_type(Type::Param(binder, 0));
    let any_bounds = u.intern_type(Type::Bounds(NOTHING, ANY));
    let params = u.intern_params(&[(x, any_bounds)]);
    let list_x = u.intern_applied(list, &[param]);
    let member = u.intern_type(Type::TypeRef(param, t));
    let bounds = [
        (Type::Bounds(param, param), 0),
        (Type::Bounds(list_x, list_x), 0),
        (Type::Bounds(member, member), 0),
        (Type::Bounds(NOTHING, list_x), 1),
        (Type::Bounds(list_x, ANY), 2),
        (Type::Bounds(NOTHING, member), 1),
        (Type::Bounds(member, ANY), 0),
        (Type::Bounds(NOTHING, ANY), 3),
    ];
    for (b, expected) in bounds {
        let info = u.intern_type(b);
        let result = u.intern_type(Type::Refined(ANY, t, info));
        let lambda = u.intern_type(Type::Lambda { binder, params, result });
        assert_eq!(u.lambda_variance_flags(lambda, &[]), Some(vec![expected]), "{}", u.show(lambda));
    }
}

#[test]
fn map_over_maps_the_parts_fold_over_visits_at_their_variances() {
    let Some(mut u) = stdlib() else { return };
    let same_bounds = |u: &Universe, t: TypeId| matches!(u.ty(t), Type::Bounds(lo, hi) if lo == hi);
    for t in composites(&mut u) {
        for v in [-1, 0, 1] {
            let mut mapped = Vec::new();
            map_over(&mut u, t, v, &mut |_, x, v| {
                mapped.push((x, v));
                Approx::Exact(x)
            });
            if !same_bounds(&u, t) {
                assert_eq!(mapped, u.parts_at(t, v), "{} at {v}", u.show(t));
            }
        }
    }
}

#[test]
fn parts_are_folded_at_their_variances() {
    let Some(mut u) = stdlib() else { return };
    let function = named_type(&mut u, "scala.Function1");
    let var = u.intern_type(Type::Var(VarId(0)));
    let wildcard = u.intern_type(Type::Bounds(NOTHING, var));
    let name = u.intern_name("x");
    let (binder, params) = (u.fresh_binder(), u.intern_params(&[(name, NOTHING)]));
    let case = u.intern_type(Type::MatchCase(NOTHING, ANY));
    let applied = u.intern_applied(function, &[var, ANY]);
    let wild = u.intern_applied(function, &[wildcard, ANY]);
    let cases = [
        (applied, 1, vec![1, -1, 1]),
        (applied, -1, vec![-1, 1, -1]),
        (wild, 1, vec![1, 1, 1]),
        (u.intern_type(Type::TypeRef(var, name)), -1, vec![0]),
        (u.intern_type(Type::This(function)), 1, vec![]),
        (u.intern_type(Type::Alias(var)), 1, vec![0]),
        (wildcard, 1, vec![-1, 1]),
        (u.intern_type(Type::Bounds(var, var)), 1, vec![0, 0]),
        (u.intern_type(Type::Lambda { binder, params, result: ANY }), 1, vec![-1, 1]),
        (u.intern_type(Type::Lambda { binder, params, result: case }), 1, vec![0, 1]),
        (u.intern_match(ANY, var, &[case]), -1, vec![-1, 0, -1]),
        (case, -1, vec![0, -1]),
    ];
    for (t, v, expected) in cases {
        let mut found = Vec::new();
        u.fold_over(t, v, &mut |_, _, v| found.push(v));
        assert_eq!(found, expected, "{} at {v}", u.show(t));
        let listed: Vec<i8> = u.parts_at(t, v).into_iter().map(|(_, v)| v).collect();
        assert_eq!(listed, expected, "parts_at of {} at {v}", u.show(t));
    }
}
