// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/Message.scala
//! The types of overloaded alternatives as one message shows them: parameters of one name in
//! clauses of other parameter names told apart by superscripts, `(a: Int)` and `(a²: Int,
//! b: Int)`, with the `where:` clause on them (dotty's `Seen.record`, `Seen.explanations`).

use super::errors::method_text;
use crate::typer::Typer;
use crate::typer::errors::WHERE;
use tasty::{NameId, TypeId};

/// The types of alternatives as one message shows them.
pub struct AlternativeTexts {
    pub types: Vec<String>,
    /// The `where:` clause on the parameters told apart, empty if none is.
    pub where_clause: String,
}

/// A clause of a method type: its parameters, whether type parameters, and whether a
/// `using` or implicit clause.
struct Clause {
    params: Vec<(NameId, TypeId)>,
    types: bool,
    implicit: bool,
}

/// Shows method types `infos` in order as one message of dotty shows them, `others` the rest of
/// its text: a value parameter named as one of another clause of other parameter names gets the
/// next superscript (`a²`) and a line in the `where:` clause. `None` where a type is not shown
/// as dotty shows it, a type parameter or a parameter of a `using` clause would be told apart,
/// or `others` names a parameter told apart.
pub fn alternative_texts(t: &mut Typer, infos: &[TypeId], others: &str) -> Option<AlternativeTexts> {
    let mut plain = Vec::new();
    for &info in infos {
        plain.push(method_text(t, info)?);
    }
    let clauses: Vec<Vec<Clause>> = infos.iter().map(|&i| clauses_of(t, i)).collect();

    let mut seen: Vec<(NameId, bool, Vec<Vec<NameId>>)> = Vec::new();
    let mut marks: Vec<Vec<Vec<usize>>> = Vec::new();
    for alt in &clauses {
        let mut alt_marks = Vec::new();
        for c in alt {
            let names: Vec<NameId> = c.params.iter().map(|&(n, _)| n).collect();
            let marks = names.iter().map(|&n| record(&mut seen, (n, c.types), &names)).collect();
            alt_marks.push(marks);
        }
        marks.push(alt_marks);
    }
    let told_apart: Vec<&(NameId, bool, Vec<Vec<NameId>>)> = seen.iter().filter(|e| e.2.len() > 1).collect();
    if told_apart.is_empty() {
        return Some(AlternativeTexts { types: plain, where_clause: String::new() });
    }

    let mut lines = Vec::new();
    for &&(name, is_type, ref binders) in &told_apart {
        let name = t.u.name(name).to_owned();
        if is_type || mentions(others, &name) {
            return None;
        }
        lines.extend((0..binders.len()).map(|i| format!("{name}{}", superscript(i))));
    }
    let mut types = Vec::new();
    for ((&info, alt), (alt_marks, plain)) in infos.iter().zip(&clauses).zip(marks.iter().zip(plain)) {
        match alt_marks.iter().flatten().all(|&m| m == 0) {
            true => types.push(plain),
            false => types.push(marked_text(t, info, alt, alt_marks, &plain)?),
        }
    }
    lines.sort();
    let width = lines.iter().map(|l| l.chars().count()).max()?;
    let lines: Vec<String> =
        lines.iter().map(|l| format!("{l:<width$} is a reference to a value parameter")).collect();
    let indent = " ".repeat(WHERE.len());
    Some(AlternativeTexts { types, where_clause: format!("{WHERE}{}\n", lines.join(&format!("\n{indent}"))) })
}

/// The clauses of method type `info`, outermost first.
fn clauses_of(t: &mut Typer, mut info: TypeId) -> Vec<Clause> {
    let mut clauses = Vec::new();
    loop {
        if let Some(m) = t.u.method(info) {
            let implicit = m.implicit || m.contextual;
            clauses.push(Clause { params: m.params.to_vec(), types: false, implicit });
            info = m.result;
        } else if let Some(p) = t.u.poly(info) {
            clauses.push(Clause { params: p.params.to_vec(), types: true, implicit: false });
            info = p.result;
        } else {
            return clauses;
        }
    }
}

/// Records parameter `key` of a clause of parameter names `names` among `seen`, and gives the
/// number of its superscript: `0` for none, as for the first clause of these names.
fn record(seen: &mut Vec<(NameId, bool, Vec<Vec<NameId>>)>, key: (NameId, bool), names: &[NameId]) -> usize {
    let at = match seen.iter().position(|e| (e.0, e.1) == key) {
        Some(at) => at,
        None => {
            seen.push((key.0, key.1, Vec::new()));
            seen.len() - 1
        }
    };
    let binders = &mut seen[at].2;
    match binders.iter().position(|b| b == names) {
        Some(i) => i,
        None => {
            binders.push(names.to_vec());
            binders.len() - 1
        }
    }
}

/// Method type `info` of clauses `clauses` shown as `plain` with the parameters marked by
/// `marks` given their superscripts; `None` for type parameters, a `using` or implicit clause,
/// or parts not shown alone as in `plain`.
fn marked_text(
    t: &mut Typer,
    info: TypeId,
    clauses: &[Clause],
    marks: &[Vec<usize>],
    plain: &str,
) -> Option<String> {
    let full = plain != t.u.show_user(info);
    let show = |t: &mut Typer, tpe| if full { t.u.show_message(tpe) } else { t.u.show_user(tpe) };
    let (mut text, mut unmarked) = (String::new(), String::new());
    let mut result = info;
    for (c, marks) in clauses.iter().zip(marks) {
        if c.types || c.implicit {
            return None;
        }
        let params: Vec<(String, String)> =
            c.params.iter().map(|&(n, tpe)| (t.u.name(n).to_owned(), show(t, tpe))).collect();
        let shown = |sup: &dyn Fn(usize) -> String| {
            let ps: Vec<String> =
                params.iter().zip(marks).map(|((n, p), &m)| format!("{n}{}: {p}", sup(m))).collect();
            format!("({})", ps.join(", "))
        };
        text.push_str(&shown(&superscript));
        unmarked.push_str(&shown(&|_| String::new()));
        result = t.u.method(result)?.result;
    }
    let result = show(t, result);
    (format!("{unmarked}: {result}") == plain).then(|| format!("{text}: {result}"))
}

/// Whether `text` has `name` as a word of its own.
fn mentions(text: &str, name: &str) -> bool {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).any(|w| w == name)
}

/// The superscript dotty gives the `i`th clause of other parameter names, none for the first.
fn superscript(i: usize) -> String {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    match i {
        0 => String::new(),
        _ => (i + 1).to_string().bytes().map(|d| DIGITS[usize::from(d - b'0')]).collect(),
    }
}
