//! NIR files as text to compare with Scala Native's: the same classes and fields in order, the
//! same methods in any order, with the same instructions and positions and the same local names,
//! scopes and variable slots in any order.

use nir::{Caches, Pool, Reader, show};

/// A part of NIR text a comparison leaves out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum Mask {
    /// The numbers of fresh names, `$1` in `$anonfun$1`.
    FreshNumbers,
    /// The columns of positions, and the positions of pickled quotes.
    Columns,
    /// With `Columns`, also the lines of positions.
    Lines,
    /// How pickled quotes encode their trees: compared as printed, without addresses.
    QuoteEncoding,
}

/// The kind of the fresh names of quote patterns' givens, `t$given1`.
const GIVEN: &str = "given";

/// `text` with the parts `masks` names replaced by `_`: numbers after a `$` or `$given` or ending
/// a local name (`<x1>`), and the column, or line and column, of a position.
pub fn masked(text: &str, masks: &[Mask]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(['$', ':', '<', '"']) {
        let (before, at) = rest.split_at(i);
        out.push_str(before);
        let in_names = out.rsplit('\n').next().is_some_and(|l| l.starts_with("names ["));
        let close = match at.as_bytes()[0] {
            b'<' => Some('>'),
            b'"' if in_names => Some('"'),
            _ => None,
        };
        if let Some(close) = close {
            let name_end = at[1..].find(close).map_or(at.len(), |n| n + 1);
            let name = masked(&at[1..name_end], masks);
            let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
            let open = &at[..1];
            match masks.contains(&Mask::FreshNumbers) && stem.len() < name.len() && !stem.is_empty() {
                true => out.push_str(&format!("{open}{stem}_")),
                false => out.push_str(&format!("{open}{name}")),
            }
            rest = &at[name_end..];
            continue;
        }
        if let Some(string) = at.strip_prefix('"') {
            let end = string.find('"').map_or(string.len(), |n| n + 1);
            let quote = masks.contains(&Mask::Columns).then(|| pickled_trees(&string[..end - 1], masks));
            match quote.flatten() {
                Some(trees) => out.push_str(&trees),
                None => out.push_str(&at[..=end]),
            }
            rest = &string[end..];
            continue;
        }
        let numbered = at[1..].strip_prefix(GIVEN).filter(|r| r.starts_with(|c: char| c.is_ascii_digit()));
        if let Some(number) = numbered.filter(|_| masks.contains(&Mask::FreshNumbers)) {
            out.push_str(&at[..=GIVEN.len()]);
            out.push('_');
            rest = number.trim_start_matches(|c: char| c.is_ascii_digit());
            continue;
        }
        let digits = at[1..].find(|c: char| !c.is_ascii_digit()).map_or(at.len(), |n| n + 1);
        let line_end = at[digits..].is_empty() || at[digits..].starts_with('\n');
        let column = out.ends_with(|c: char| c.is_ascii_digit()) && line_end;
        let mask = match at.as_bytes()[0] {
            b'$' => masks.contains(&Mask::FreshNumbers),
            _ => column && masks.contains(&Mask::Columns),
        };
        if mask && column && masks.contains(&Mask::Lines) {
            out.truncate(out.trim_end_matches(|c: char| c.is_ascii_digit()).len());
            out.push('_');
        }
        match mask && digits > 1 {
            true => out.push_str(&format!("{}_", &at[..1])),
            false => out.push_str(&at[..digits.max(1)]),
        }
        rest = &at[digits.max(1)..];
    }
    out + rest
}

/// The trees and names of pickled quote `text`, a TASTy file in base64, without its header and
/// positions, with `QuoteEncoding` among `masks` without addresses; `None` if it is not one.
fn pickled_trees(text: &str, masks: &[Mask]) -> Option<String> {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.bytes().take_while(|&c| c != b'=') {
        acc = acc << 6 | DIGITS.iter().position(|&d| d == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((acc >> bits) as u8);
        }
    }
    let file = tasty::Tasty::parse(&bytes).ok()?;
    let ast = tasty::Ast::parse(file.section("ASTs")?.bytes).ok()?;
    let fresh: &[Mask] = if masks.contains(&Mask::FreshNumbers) { &[Mask::FreshNumbers] } else { &[] };
    let mut trees = masked(&tasty::dump(&ast, &file.names), fresh).replace('\n', "; ");
    if masks.contains(&Mask::QuoteEncoding) {
        let mut out = String::new();
        let mut parts = trees.split(['@', '#']);
        out.push_str(parts.next().unwrap_or_default());
        for part in parts {
            out.push('_');
            out.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
        }
        trees = out;
    }
    Some(format!("<quote {trees}>"))
}

/// NIR file `data` as text: whether it has entry points, the classes and fields in order, then
/// the methods sorted, the parts `masks` names left out.
pub fn decoded(data: &[u8], masks: &[Mask]) -> Vec<String> {
    let (mut caches, mut pool) = (Caches::default(), Pool::default());
    let mut reader = Reader::new(data, &mut caches, &mut pool).unwrap();
    let entry_points = format!("entry points: {}", reader.prelude.has_entry_points);
    let defns = reader.all().unwrap();
    let is_method =
        |d: &&nir::Defn| matches!(d.kind, nir::DefnKind::Define { .. } | nir::DefnKind::Declare { .. });
    let (methods, others): (Vec<_>, Vec<_>) = defns.iter().partition(is_method);
    let text = |d: &nir::Defn| masked(&show::defn_with_debug_info(&pool, d), masks);
    let mut methods: Vec<String> = methods.iter().map(|d| vars_by_name(&text(d))).collect();
    methods.sort();
    let others = others.iter().map(|d| text(d));
    std::iter::once(entry_points).chain(others).chain(methods).collect()
}

/// The first difference of NIR files `ours` and `theirs` as `decoded` gives them with `masks`, if
/// any.
pub fn difference(ours: &[u8], theirs: &[u8], masks: &[Mask]) -> Option<String> {
    let (ours, theirs) = (decoded(ours, masks), decoded(theirs, masks));
    if let Some((a, b)) = ours.iter().zip(&theirs).find(|(a, b)| a != b) {
        return Some(first_difference(a, b));
    }
    (ours.len() != theirs.len()).then(|| format!("{} definitions, Scala Native {}", ours.len(), theirs.len()))
}

/// Method text `text` with its local variable slots in name order: nscplugin keeps them in a
/// `Set`, whose order beyond four elements follows dotty's symbol ids.
fn vars_by_name(text: &str) -> String {
    let var = |line: &str| -> Option<(u64, String)> {
        let rest = line.strip_prefix("  %")?;
        let (id, rest) = rest.split_once(" <")?;
        let (name, rest) = rest.split_once('>')?;
        rest.starts_with(" = var[")
            .then(|| (id.parse().ok(), name.to_owned()))
            .and_then(|(i, n)| Some((i?, n)))
    };
    let vars: Vec<(u64, String)> = text.lines().filter_map(var).collect();
    if vars.len() < 2 {
        return text.to_owned();
    }
    let mut ids: Vec<u64> = vars.iter().map(|&(i, _)| i).collect();
    ids.sort_unstable();
    let mut by_name = vars.clone();
    by_name.sort_by(|a, b| a.1.cmp(&b.1));
    let map: std::collections::HashMap<u64, u64> =
        by_name.iter().zip(&ids).map(|(&(old, _), &new)| (old, new)).collect();
    let renumber = |line: &str| -> String {
        let mut out = String::new();
        let mut rest = line;
        while let Some(i) = rest.find('%') {
            out.push_str(&rest[..=i]);
            rest = &rest[i + 1..];
            let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            let id = rest[..digits].parse().ok().and_then(|n: u64| map.get(&n).copied());
            match id {
                Some(new) => out.push_str(&new.to_string()),
                None => out.push_str(&rest[..digits]),
            }
            rest = &rest[digits..];
        }
        out + rest
    };
    let mut lines: Vec<String> = text.lines().map(renumber).collect();
    let slots: Vec<usize> =
        lines.iter().enumerate().filter(|(_, l)| var(l).is_some()).map(|(i, _)| i).collect();
    let mut var_lines: Vec<String> = slots.iter().map(|&i| lines[i].clone()).collect();
    var_lines.sort_by_key(|l| var(l).map(|(i, _)| i));
    for (&i, line) in slots.iter().zip(var_lines) {
        lines[i] = line;
    }
    for line in lines.iter_mut().filter(|l| l.starts_with("names [")) {
        let mut names: Vec<(u64, String)> = line["names [".len()..line.len() - 1]
            .split("), (")
            .filter_map(|e| {
                let (id, name) = e.trim_matches(|c| c == '(' || c == ')').split_once(", ")?;
                let id: u64 = id.parse().ok()?;
                Some((map.get(&id).copied().unwrap_or(id), name.to_owned()))
            })
            .collect();
        names.sort();
        let entries: Vec<String> = names.iter().map(|(i, n)| format!("({i}, {n})")).collect();
        *line = format!("names [{}]", entries.join(", "));
    }
    lines.join("\n")
}

/// The first line where `ours` and `theirs` differ, with the definition's first line, then both
/// definitions.
fn first_difference(ours: &str, theirs: &str) -> String {
    let header = ours.lines().next().unwrap_or_default();
    let (a, b): (Vec<&str>, Vec<&str>) = (ours.lines().collect(), theirs.lines().collect());
    let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
    let line = |v: &[&str]| v.get(i).copied().unwrap_or("<end>").to_owned();
    format!(
        "{header}\nline {i}:\n  ours:   {}\n  theirs: {}\n\nours:\n{ours}\ntheirs:\n{theirs}",
        line(&a),
        line(&b)
    )
}
