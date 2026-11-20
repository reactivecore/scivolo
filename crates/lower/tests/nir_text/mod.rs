//! NIR files as text to compare with Scala Native's: the same classes and fields in order, the
//! same methods in any order, with the same instructions and positions and the same local names,
//! scopes and variable slots in any order.

use nir::{Caches, Pool, Reader, show};

/// NIR file `data` as text: whether it has entry points, the classes and fields in order, then
/// the methods sorted.
fn decoded(data: &[u8]) -> Vec<String> {
    let (mut caches, mut pool) = (Caches::default(), Pool::default());
    let mut reader = Reader::new(data, &mut caches, &mut pool).unwrap();
    let entry_points = format!("entry points: {}", reader.prelude.has_entry_points);
    let defns = reader.all().unwrap();
    let is_method =
        |d: &&nir::Defn| matches!(d.kind, nir::DefnKind::Define { .. } | nir::DefnKind::Declare { .. });
    let (methods, others): (Vec<_>, Vec<_>) = defns.iter().partition(is_method);
    let mut methods: Vec<String> =
        methods.iter().map(|d| vars_by_name(&show::defn_with_debug_info(&pool, d))).collect();
    methods.sort();
    let others = others.iter().map(|d| show::defn_with_debug_info(&pool, d));
    std::iter::once(entry_points).chain(others).chain(methods).collect()
}

/// The first difference of NIR files `ours` and `theirs` as `decoded` gives them, if any.
pub fn difference(ours: &[u8], theirs: &[u8]) -> Option<String> {
    let (ours, theirs) = (decoded(ours), decoded(theirs));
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
