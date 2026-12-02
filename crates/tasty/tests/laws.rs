//! Laws of the relations between the types of `fixtures/subtype-types.txt`; that lub and glb are
//! least and greatest is checked in `subtype.rs`.

mod support;

use std::collections::HashSet;
use support::{parse, universe};
use tasty::{NOTHING, NoVars, SymbolId, Type, TypeId, Universe};

/// Number of failures listed in a panic message.
const SHOWN_FAILURES: usize = 40;

/// The pairs that hold through a third type only, in dotc as well (`fixtures/subtype-oracle.tsv`).
const NOT_TRANSITIVE_IN_DOTC: [&str; 4] = [
    "scala.collection.immutable.List[java.lang.String] <: scala.collection.Iterable[? >: scala.Int] ",
    "scala.collection.immutable.Nil.type <: scala.collection.Iterable[? >: scala.Int] ",
    "scala.*:[scala.Int, scala.*:[java.lang.String, scala.EmptyTuple]] <: java.io.Serializable ",
    "scala.*:[scala.Int, scala.*:[java.lang.String, scala.EmptyTuple]] <: scala.Product & java.io.Serializable ",
];

/// #608: an intersection of arrays that is not below its parts, where it is in dotc.
const ARRAYS_NOT_BELOW_PARTS: [&str; 4] = [
    "scala.Array[scala.Int] & scala.Array[? <: java.lang.Object]: not is below its left part",
    "scala.Array[scala.Int] & scala.Array[? <: java.lang.Object]: not commutes",
    "scala.Array[? <: java.lang.Object] & scala.Array[scala.Int]: not is below its right part",
    "scala.Array[? <: java.lang.Object] & scala.Array[scala.Int]: not commutes",
];

/// #609: refined and opaque types without base classes, which have those of their upper bound in
/// dotc.
const NO_BASE_CLASSES: [&str; 6] = [
    "scala.IArray[scala.Int] in ",
    "scala.IArray[scala.Any] in ",
    "oracle.HasX in ",
    "oracle.HasF in ",
    "oracle.HasFString in ",
    "oracle.BoxInt in ",
];

/// A type of the fixture under its name there.
#[derive(Clone, Copy)]
struct Named {
    name: &'static str,
    ty: TypeId,
}

fn fixture_types(u: &mut Universe) -> Vec<Named> {
    let names = include_str!("fixtures/subtype-types.txt").lines().filter(|l| !l.is_empty());
    let types: Vec<_> = names.map(|name| Named { name, ty: parse(u, name) }).collect();
    assert!(types.len() > 100, "{} fixture types", types.len());
    types
}

fn assert_none(wrong: &[String]) {
    assert_only(wrong, &[]);
}

/// Checks that each failure starts with one of `known`, and each of them with one of the failures.
fn assert_only(wrong: &[String], known: &[&str]) {
    let new: Vec<&str> =
        wrong.iter().map(String::as_str).filter(|w| !known.iter().any(|k| w.starts_with(k))).collect();
    let shown = &new[..new.len().min(SHOWN_FAILURES)];
    assert!(new.is_empty(), "{} failures:\n{}", new.len(), shown.join("\n"));
    for k in known {
        assert!(wrong.iter().any(|w| w.starts_with(k)), "no longer fails: {k}");
    }
}

fn same_type(u: &mut Universe, a: TypeId, b: TypeId) -> bool {
    u.is_same_type_in(a, b, &mut NoVars)
}

#[test]
fn subtyping_is_reflexive() {
    let Some(mut u) = universe() else { return };
    let mut wrong = Vec::new();
    for a in fixture_types(&mut u) {
        let or_nothing = u.intern_type(Type::Or(a.ty, NOTHING, false));
        for (x, y) in [(a.ty, a.ty), (a.ty, or_nothing), (or_nothing, a.ty)] {
            if !u.is_subtype(x, y) {
                wrong.push(format!("{} is not below {}", u.show(x), u.show(y)));
            }
        }
    }
    assert_none(&wrong);
}

#[test]
fn subtyping_is_transitive() {
    let Some(mut u) = universe() else { return };
    let types = fixture_types(&mut u);
    let n = types.len();
    let sub: Vec<Vec<bool>> =
        types.iter().map(|a| types.iter().map(|b| u.is_subtype(a.ty, b.ty)).collect()).collect();
    let mut wrong = Vec::new();
    for i in 0..n {
        for j in (0..n).filter(|&j| sub[i][j]) {
            for k in (0..n).filter(|&k| sub[j][k] && !sub[i][k]) {
                let [a, b, c] = [i, j, k].map(|x| types[x].name);
                wrong.push(format!("{a} <: {c} through {b}"));
            }
        }
    }
    assert_only(&wrong, &NOT_TRANSITIVE_IN_DOTC);
}

#[test]
fn type_equality_is_symmetric_and_mutual_subtyping() {
    let Some(mut u) = universe() else { return };
    let types = fixture_types(&mut u);
    let mut wrong = Vec::new();
    for a in &types {
        for b in &types {
            let (ab, ba) = (same_type(&mut u, a.ty, b.ty), same_type(&mut u, b.ty, a.ty));
            let mutual = u.is_subtype(a.ty, b.ty) && u.is_subtype(b.ty, a.ty);
            if ab != ba || ab != mutual {
                wrong.push(format!("{} = {}: {ab}, reversed {ba}, mutual {mutual}", a.name, b.name));
            }
        }
    }
    assert_none(&wrong);
}

#[test]
fn unions_and_intersections_bound_their_parts_and_commute() {
    let Some(mut u) = universe() else { return };
    let types = fixture_types(&mut u);
    let mut wrong = Vec::new();
    for a in &types {
        for b in &types {
            let [or, ro] = [(a, b), (b, a)].map(|(x, y)| u.intern_type(Type::Or(x.ty, y.ty, false)));
            let [and, dna] = [(a, b), (b, a)].map(|(x, y)| u.intern_type(Type::And(x.ty, y.ty)));
            let laws = [
                ("is above its left part", a.ty, or),
                ("is above its right part", b.ty, or),
                ("commutes", or, ro),
            ];
            for (law, x, y) in laws {
                if !u.is_subtype(x, y) {
                    wrong.push(format!("{} | {}: not {law}", a.name, b.name));
                }
            }
            let laws = [
                ("is below its left part", and, a.ty),
                ("is below its right part", and, b.ty),
                ("commutes", and, dna),
            ];
            for (law, x, y) in laws {
                if !u.is_subtype(x, y) {
                    wrong.push(format!("{} & {}: not {law}", a.name, b.name));
                }
            }
        }
    }
    assert_only(&wrong, &ARRAYS_NOT_BELOW_PARTS);
}

#[test]
fn lub_and_glb_of_ordered_types_are_the_larger_and_the_smaller() {
    let Some(mut u) = universe() else { return };
    let types = fixture_types(&mut u);
    let mut wrong = Vec::new();
    for a in &types {
        for b in &types {
            if !u.is_subtype(a.ty, b.ty) {
                continue;
            }
            let pairs = [("lub", u.lub(a.ty, b.ty), b), ("glb", u.glb(a.ty, b.ty), a)];
            for (op, found, expected) in pairs {
                if !same_type(&mut u, found, expected.ty) {
                    wrong.push(format!("{op} of {} <: {}: {}", a.name, b.name, u.show(found)));
                }
            }
        }
    }
    assert_none(&wrong);
}

#[test]
fn dealiased_types_are_equal_and_erase_alike() {
    let Some(mut u) = universe() else { return };
    let mut wrong = Vec::new();
    for a in fixture_types(&mut u) {
        let dealiased = u.dealias(a.ty);
        if !same_type(&mut u, a.ty, dealiased) {
            wrong.push(format!("{} is not {}", a.name, u.show(dealiased)));
        }
        let (erased, expected) = (u.erase(dealiased), u.erase(a.ty));
        if erased != expected {
            wrong.push(format!("{} erases to {expected:?}, dealiased to {erased:?}", a.name));
        }
    }
    assert_none(&wrong);
}

/// Whether `t` derives from class `base`: one part of an intersection, both parts of a union but
/// for `Nothing` and `Null` (dotty's `derivesFrom`).
fn derives_from(u: &mut Universe, t: TypeId, base: SymbolId) -> bool {
    match *u.types().get(t) {
        Type::And(a, b) => derives_from(u, a, base) || derives_from(u, b, base),
        Type::Or(a, b, _) => {
            let bottom = |u: &mut Universe, t| {
                let c = u.class_symbol(t);
                c.is_some_and(|c| c == u.defn().nothing || c == u.defn().null)
            };
            match (bottom(u, a), bottom(u, b)) {
                (true, _) => derives_from(u, b, base),
                (_, true) => derives_from(u, a, base),
                _ => derives_from(u, a, base) && derives_from(u, b, base),
            }
        }
        _ => u.base_classes(t).contains(&base),
    }
}

#[test]
fn base_types_exist_for_base_classes_only_and_are_supertypes() {
    let Some(mut u) = universe() else { return };
    let types = fixture_types(&mut u);
    let classes: HashSet<SymbolId> = types.iter().flat_map(|t| u.base_classes(t.ty)).collect();
    assert!(classes.len() > 100, "{} base classes", classes.len());

    let mut wrong = Vec::new();
    for t in &types {
        for &class in &classes {
            let derives = derives_from(&mut u, t.ty, class);
            let found = u.base_type(t.ty, class);
            let shown = found.map(|b| u.show(b));
            if derives != found.is_some() {
                wrong.push(format!("{} in {}: {shown:?}, derives {derives}", t.name, u.full_name(class)));
            }
            if found.is_some_and(|b| !u.is_subtype(t.ty, b)) {
                wrong.push(format!("{} is not below its base type {shown:?}", t.name));
            }
        }
    }
    assert_only(&wrong, &NO_BASE_CLASSES);
}
