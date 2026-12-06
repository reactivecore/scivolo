//! Type operations against dotc 3.9.0 (`just type-oracle`), with the definitions of
//! `fixtures/subtype/Prelude.scala`: `lub`, its join (dotty's `orDominator`) and `glb` of the pairs
//! of types in `fixtures/lub-types.txt`; the base types of `fixtures/base-types.txt` with the
//! classes of `fixtures/base-classes.txt`; the member types of `fixtures/members.txt`; erasures
//! of `fixtures/erasure-types.txt`; match type reductions of `fixtures/reduce-types.txt`;
//! signatures of the methods of `fixtures/signatures.txt`. A type matches when it is equivalent
//! (a subtype both ways) to dotc's, an erased name when it is equal. Each `fixtures/*-differs.txt`
//! lists the known differences (`differs`) and dotc's results the test cannot read (`unread`); a
//! change to either fails.

mod support;

use std::collections::BTreeSet;

use support::{parse, universe};
use tasty::{Erased, Kind, Type, TypeId, Universe, tags};

#[test]
fn lub_and_glb_match_dotc_but_for_the_listed_differences() {
    let Some(mut u) = universe() else { return };
    let mut differs = BTreeSet::new();
    for line in include_str!("fixtures/lub-oracle.tsv").lines() {
        let [a, b, lub, join, glb] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("bad line {line}")
        };
        let (ta, tb) = (parse(&mut u, a), parse(&mut u, b));

        let ours_lub = u.lub(ta, tb);
        let ours_join = u.join(ours_lub);
        let ours_glb = u.glb(ta, tb);

        for (op, ours, dotc) in
            [("lub", Some(ours_lub), lub), ("join", ours_join, join), ("glb", Some(ours_glb), glb)]
        {
            let Some(theirs) = parse_result(&mut u, dotc) else {
                differs.insert(format!("unread\t{op}\t{a}\t{b}"));
                continue;
            };
            if !ours.is_some_and(|ours| equivalent(&mut u, ours, theirs)) {
                differs.insert(format!("differs\t{op}\t{a}\t{b}"));
            }
        }
    }
    assert_listed(&differs, include_str!("fixtures/lub-differs.txt"), "lub-differs.txt");
}

#[test]
fn base_types_match_dotc_but_for_the_listed_differences() {
    let Some(mut u) = universe() else { return };
    let mut differs = BTreeSet::new();
    for line in include_str!("fixtures/base-oracle.tsv").lines() {
        let [t, class, dotc] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("bad line {line}") };
        let ty = parse(&mut u, t);
        let class_type = parse(&mut u, class);
        let base = u.class_symbol(class_type).unwrap_or_else(|| panic!("no class {class}"));

        let ours = u.base_type(ty, base);

        let matches = match (dotc, ours) {
            ("<none>", ours) => ours.is_none(),
            (_, None) => false,
            (dotc, Some(ours)) => {
                let Some(theirs) = parse_result(&mut u, dotc) else {
                    differs.insert(format!("unread\t{t}\t{class}"));
                    continue;
                };
                equivalent(&mut u, ours, theirs)
            }
        };
        if !matches {
            differs.insert(format!("differs\t{t}\t{class}"));
        }
    }
    assert_listed(&differs, include_str!("fixtures/base-differs.txt"), "base-differs.txt");
}

#[test]
fn member_types_match_dotc_but_for_the_listed_differences() {
    let Some(mut u) = universe() else { return };
    let mut differs = BTreeSet::new();
    for line in include_str!("fixtures/member-oracle.tsv").lines() {
        let [prefix, name, member_info, denot_info] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("bad line {line}")
        };
        let ty = parse(&mut u, prefix);
        let (simple, is_type) = name.strip_prefix("type ").map_or((name, false), |n| (n, true));
        let members: Vec<_> = (u.member_of_type(ty, simple).into_iter())
            .filter(|&m| u.symbol(m).kind.is_type() == is_type)
            .collect();
        let ours = match members[..] {
            [] => None,
            [m, ..] => Some((u.member_info(ty, m), u.symbol(m).kind)),
        };

        for (op, dotc) in [("memberInfo", member_info), ("member", denot_info)] {
            let matches = match (dotc, ours) {
                ("<none>", ours) => ours.is_none(),
                ("<overloaded>", _) => members.len() > 1,
                (_, None) => false,
                _ if members.len() > 1 => false,
                (dotc, Some((ours, kind))) => match same_info(&mut u, ours, kind, dotc) {
                    Some(same) => same,
                    None => {
                        differs.insert(format!("unread\t{op}\t{prefix}\t{name}"));
                        continue;
                    }
                },
            };
            if !matches {
                differs.insert(format!("differs\t{op}\t{prefix}\t{name}"));
            }
        }
    }
    assert_listed(&differs, include_str!("fixtures/member-differs.txt"), "member-differs.txt");
}

#[test]
fn erasures_match_dotc_but_for_the_listed_differences() {
    let Some(mut u) = universe() else { return };
    let mut differs = BTreeSet::new();
    for line in include_str!("fixtures/erasure-oracle.tsv").lines() {
        let [t, erasure, sig_name] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("bad line {line}")
        };
        let ty = parse(&mut u, t);

        let boxed = u.erase_boxed(ty).boxing_unit();
        let value = u.erase_value(ty).boxing_unit();

        for (op, ours, dotc) in [("erasure", boxed, erasure), ("sigName", value, sig_name)] {
            if flat(&erased_name(&ours)) != flat(dotc) {
                differs.insert(format!("differs\t{op}\t{t}"));
            }
        }
    }
    assert_listed(&differs, include_str!("fixtures/erasure-differs.txt"), "erasure-differs.txt");
}

#[test]
fn signatures_match_dotc_but_for_the_listed_differences() {
    let Some(mut u) = universe() else { return };
    let mut differs = BTreeSet::new();
    for line in include_str!("fixtures/signature-oracle.tsv").lines() {
        let [prefix, name, dotc] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("bad line {line}")
        };
        let ty = parse(&mut u, prefix);
        let methods: Vec<_> =
            (u.member_of_type(ty, name).into_iter()).filter(|&m| u.symbol(m).kind == Kind::Def).collect();
        let [m] = methods[..] else { panic!("no single method {name} of {prefix}") };

        let info = u.info(m);
        let scala2 = u.erased_as_scala2(m);
        let (params, result) = u.info_signature(info, scala2).expect(name);

        let params: Vec<_> = params.iter().map(|p| flat(&param_sig_name(&format!("{p:?}")))).collect();
        let (dotc_params, dotc_result) = method_parts(dotc).expect(dotc);
        let dotc_params: Vec<_> = dotc_params.iter().map(|p| flat(p)).collect();
        if params != dotc_params || flat(&erased_name(&result)) != flat(dotc_result) {
            differs.insert(format!("differs\t{prefix}\t{name}"));
        }
    }
    assert_listed(&differs, include_str!("fixtures/signature-differs.txt"), "signature-differs.txt");
}

#[test]
fn match_type_reductions_match_dotc_but_for_the_listed_differences() {
    let Some(mut u) = universe() else { return };
    let mut differs = BTreeSet::new();
    for line in include_str!("fixtures/reduce-oracle.tsv").lines() {
        let [t, dotc] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("bad line {line}") };
        let ty = parse(&mut u, t);

        let ours = u.try_normalize(ty);

        let matches = match (dotc, ours) {
            ("<irreducible>", ours) => ours.is_none(),
            (dotc, ours) => {
                let Some(theirs) = parse_result(&mut u, dotc) else {
                    differs.insert(format!("unread\t{t}"));
                    continue;
                };
                let ours = ours.unwrap_or(ty);
                u.underlying_match(ours).is_none() && equivalent(&mut u, ours, theirs)
            }
        };
        if !matches {
            differs.insert(format!("differs\t{t}"));
        }
    }
    assert_listed(&differs, include_str!("fixtures/reduce-differs.txt"), "reduce-differs.txt");
}

/// Names erased type `e` as dotty's `sigName` does: a primitive or `Unit` by its Scala class, an
/// array as its element and `[]`, a value class's value as its underlying type.
fn erased_name(e: &Erased) -> String {
    match e {
        Erased::Prim(c) => match PRIMITIVES.iter().find(|(l, _)| l == c) {
            Some((_, name)) => format!("scala.{name}"),
            None => format!("<primitive {c}>"),
        },
        Erased::Unit => "scala.Unit".into(),
        Erased::Nothing => "scala.Nothing".into(),
        Erased::Null => "scala.Null".into(),
        Erased::Class(name) => name.clone(),
        Erased::Array(elem) => format!("{}[]", erased_name(elem)),
        Erased::Value(_, underlying) => erased_name(underlying),
    }
}

/// Names a part of a signature, given as its `Debug` text (the crate does not export its type):
/// a type parameter clause by its length, a parameter as `erased_name` does.
fn param_sig_name(debug: &str) -> String {
    if let Some(n) = debug.strip_prefix("TypeParams(").and_then(|r| r.strip_suffix(')')) {
        return n.to_string();
    }
    let erased = debug.strip_prefix("Param(").and_then(|r| r.strip_suffix(')')).expect(debug);
    erased_debug_name(erased)
}

/// Names an `Erased` given as its `Debug` text as `erased_name` does.
fn erased_debug_name(debug: &str) -> String {
    let inner = |prefix: &str| debug.strip_prefix(prefix).and_then(|r| r.strip_suffix(')'));
    if let Some(c) = inner("Prim('").and_then(|r| r.strip_suffix('\'')) {
        return erased_name(&Erased::Prim(c.chars().next().unwrap()));
    }
    if let Some(name) = inner("Class(\"").and_then(|r| r.strip_suffix('"')) {
        return name.to_string();
    }
    if let Some(elem) = inner("Array(") {
        return format!("{}[]", erased_debug_name(elem));
    }
    if let Some(value) = inner("Value(") {
        let (_, underlying) = value.split_once(", ").expect(debug);
        return erased_debug_name(underlying);
    }
    format!("scala.{debug}")
}

/// The primitives by their mangled letter.
const PRIMITIVES: [(char, &str); 8] = [
    ('z', "Boolean"),
    ('c', "Char"),
    ('b', "Byte"),
    ('s', "Short"),
    ('i', "Int"),
    ('j', "Long"),
    ('f', "Float"),
    ('d', "Double"),
];

/// Writes class name `name` with `$` between all its parts, so that dotty's full names (`a.B.C`,
/// `a.O$.C`) and binary names (`a.B$C`, `a.O$C`) of a class compare equal.
fn flat(name: &str) -> String {
    name.replace("$.", "$").replace('.', "$")
}

/// Fails unless `differs` holds exactly the rows of `listed`, the text of fixture `file`.
fn assert_listed(differs: &BTreeSet<String>, listed: &str, file: &str) {
    let listed: BTreeSet<String> = listed.lines().filter(|l| !l.is_empty()).map(String::from).collect();
    let new: Vec<_> = differs.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(differs).collect();
    eprintln!("{file}: differs = {}", differs.len());
    new.iter().for_each(|row| eprintln!("new\t{row}"));
    gone.iter().for_each(|row| eprintln!("gone (remove from {file})\t{row}"));
    assert!(new.is_empty() && gone.is_empty(), "{} new, {} gone differences", new.len(), gone.len());
}

fn equivalent(u: &mut Universe, a: TypeId, b: TypeId) -> bool {
    u.is_subtype(a, b) && u.is_subtype(b, a)
}

/// Compares the info `ours` of a member of kind `kind` with `dotc`, as
/// `fixtures/decide/Decide.scala` shows it: `= T` an alias, `>: L <: H` bounds, `=> T` a by-name
/// result, `(P1, P2)R` a method, else a value type; None if `dotc` cannot be read. The universe
/// gives an alias member's right-hand side and a parameterless method's result type bare, so a
/// bare type of a `def` matches only dotc's `=> T`, and a value type only a `val`.
fn same_info(u: &mut Universe, ours: TypeId, kind: Kind, dotc: &str) -> Option<bool> {
    let ty = *u.ty(ours);
    if let Some(alias) = dotc.strip_prefix("= ") {
        let theirs = parse_result(u, alias)?;
        return Some(match ty {
            Type::Alias(a) => equivalent(u, a, theirs),
            Type::Bounds(..) => false,
            _ => kind == Kind::Type && equivalent(u, ours, theirs),
        });
    }
    if let Some(bounds) = dotc.strip_prefix(">: ") {
        let (lo, hi) = bounds.split_once(" <: ")?;
        let (lo, hi) = (parse_result(u, lo)?, parse_result(u, hi)?);
        return Some(matches!(ty, Type::Bounds(l, h) if equivalent(u, l, lo) && equivalent(u, h, hi)));
    }
    if let Some(result) = dotc.strip_prefix("=> ") {
        let theirs = parse_result(u, result)?;
        return Some(match ty {
            Type::ByName(r) => equivalent(u, r, theirs),
            _ => kind == Kind::Def && equivalent(u, ours, theirs),
        });
    }
    if let Some((params, result)) = method_parts(dotc) {
        let Type::Method { params: ours_params, result: ours_result, .. } = ty else { return Some(false) };
        let ours_params: Vec<TypeId> = u.params_of(ours_params).iter().map(|&(_, t)| t).collect();
        if ours_params.len() != params.len() {
            return Some(false);
        }
        for (&o, p) in ours_params.iter().zip(params) {
            let theirs = parse_result(u, p)?;
            if !equivalent(u, o, theirs) {
                return Some(false);
            }
        }
        return same_info(u, ours_result, Kind::Val, result);
    }
    let theirs = parse_result(u, dotc)?;
    Some(kind != Kind::Def && equivalent(u, ours, theirs))
}

/// Splits `(P1, P2)R` into its parameter types and result; None for another type.
fn method_parts(s: &str) -> Option<(Vec<&str>, &str)> {
    let rest = s.strip_prefix('(')?;
    let [params, ..] = split_top(rest, ")")[..] else { return None };
    let result = rest.get(params.len() + 1..)?;
    if result.is_empty() || result.starts_with(' ') {
        return None;
    }
    let params = if params.is_empty() { Vec::new() } else { split_top(params, ", ") };
    Some((params, result))
}

/// Parses a result of `fixtures/decide/Decide.scala`: `|` binds weaker than `&`, a union inside an
/// intersection is in parentheses; None for a type it shows as unsupported or with parentheses
/// inside type arguments.
fn parse_result(u: &mut Universe, s: &str) -> Option<TypeId> {
    if s.contains("<unsupported") {
        return None;
    }
    for (sep, make) in [(" | ", or as fn(TypeId, TypeId) -> Type), (" & ", Type::And)] {
        let parts = split_top(s, sep);
        if parts.len() > 1 {
            let mut t = parse_result(u, parts[0])?;
            for p in &parts[1..] {
                let r = parse_result(u, p)?;
                t = u.intern_type(make(t, r));
            }
            return Some(t);
        }
    }
    if let Some(inner) = s.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        return parse_result(u, inner);
    }
    if s.contains('(') {
        return None;
    }
    match s {
        "true" => Some(u.intern_type(Type::Constant(tags::TRUEconst, 0))),
        "false" => Some(u.intern_type(Type::Constant(tags::FALSEconst, 0))),
        _ => Some(parse(u, s)),
    }
}

fn or(a: TypeId, b: TypeId) -> Type {
    Type::Or(a, b, false)
}

/// Splits `s` at the occurrences of `sep` outside parentheses and brackets.
fn split_top<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    let (mut parts, mut depth, mut start, mut i) = (Vec::new(), 0, 0, 0);
    while i < s.len() {
        match s.as_bytes()[i] {
            b'(' | b'[' => depth += 1,
            b')' | b']' if depth > 0 => depth -= 1,
            _ if depth == 0 && s[i..].starts_with(sep) => {
                parts.push(&s[start..i]);
                i += sep.len();
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(&s[start..]);
    parts
}
