//! Type operations against dotc 3.9.0 (`just type-oracle`), with the definitions of
//! `fixtures/subtype/Prelude.scala`: `lub`, its join (dotty's `orDominator`) and `glb` of the pairs
//! of types in `fixtures/lub-types.txt`; the base types of `fixtures/base-types.txt` with the
//! classes of `fixtures/base-classes.txt`; the member types of `fixtures/members.txt`. A result
//! matches when it is equivalent (a subtype both ways) to dotc's. Each `fixtures/*-differs.txt`
//! lists the known differences (`differs`) and dotc's results the test cannot read (`unread`); a
//! change to either fails.

mod support;

use std::collections::BTreeSet;

use support::{parse, universe};
use tasty::{Kind, Type, TypeId, Universe};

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
    Some(parse(u, s))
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
