//! Least upper and greatest lower bounds against dotc 3.9.0 (`just lub-oracle`): `lub`, its
//! join (dotty's `orDominator`) and `glb` of the pairs of types in `fixtures/lub-types.txt`, with
//! the definitions of `fixtures/subtype/Prelude.scala`. A result matches when it is equivalent
//! (a subtype both ways) to dotc's. `fixtures/lub-differs.txt` lists the known differences
//! (`differs`) and dotc's results the test cannot read (`unread`); a change to either fails.

mod support;

use std::collections::BTreeSet;

use support::{parse, universe};
use tasty::{Type, TypeId, Universe};

#[test]
fn lub_and_glb_match_dotc_but_for_the_listed_differences() {
    let Some(mut u) = universe() else { return };
    let oracle = include_str!("fixtures/lub-oracle.tsv");
    let mut differs = BTreeSet::new();
    for line in oracle.lines() {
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
            if !ours.is_some_and(|ours| u.is_subtype(ours, theirs) && u.is_subtype(theirs, ours)) {
                differs.insert(format!("differs\t{op}\t{a}\t{b}"));
            }
        }
    }

    let listed: BTreeSet<String> = include_str!("fixtures/lub-differs.txt")
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    let new: Vec<_> = differs.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&differs).collect();
    eprintln!("differs = {}", differs.len());
    new.iter().for_each(|row| eprintln!("new\t{row}"));
    gone.iter().for_each(|row| eprintln!("gone (remove from lub-differs.txt)\t{row}"));
    assert!(new.is_empty() && gone.is_empty(), "{} new, {} gone differences", new.len(), gone.len());
}

/// Parses a result of `fixtures/lub/Decide.scala`: `|` binds weaker than `&`, a union inside an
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
            b')' | b']' => depth -= 1,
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
