// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The fields of a case class as spaces (dotty's `signature`, `expandCaseClass`,
//! `containsUninhabitedField`).

use super::space::{Prod, Space};
use super::{Exhaustivity, Res, Unsupported};
use crate::typer::Typer;
use crate::typer::extractor_members::{extractor_member, product_selectors};
use tasty::tags::{ABSTRACT, CASEaccessor, LAZY, TRAIT};
use tasty::{Kind, NOTHING, TypeId};

impl Exhaustivity {
    /// Product `p` with the fields of case class type `scrutinee` as its arguments and `tpe` as
    /// its type (dotty's `signature` of a synthetic `unapply`); refuses a class whose fields do
    /// not match the pattern's arguments.
    pub fn expand(&mut self, t: &mut Typer<'_>, tpe: TypeId, scrutinee: TypeId, p: &Prod) -> Res<Prod> {
        self.step()?;
        let fields = field_types(t, scrutinee, p.args.len()).ok_or(Unsupported)?;
        let args = fields.into_iter().map(|f| Space::Typ(f, false)).collect();
        Ok(Prod { tpe, fun: p.fun, args })
    }

    /// Whether `tp` is a case class, not abstract, with a field that has no values (dotty's
    /// `expandCaseClass` in `simplify`), as `S(witness: Eq[Int, String])` when no child of `Eq`
    /// fits `Eq[Int, String]`; a class inside its own fields counts as having values.
    pub fn has_empty_field(&mut self, t: &mut Typer<'_>, tp: TypeId) -> Res<bool> {
        if let Some(&empty) = self.empty_fields.get(&tp) {
            return Ok(empty);
        }
        let Some(cls) = t.u.class_symbol(tp) else { return Ok(false) };
        let flags = t.u.symbol(cls).flags;
        let case_class = flags.has(tasty::tags::CASE) && !flags.has(ABSTRACT) && !flags.has(TRAIT);
        if !case_class || t.u.is_module_class(cls) || t.is_term_ref(tp) || self.expanding.contains(&cls) {
            return Ok(false);
        }
        let Some(fields) = field_types(t, tp, usize::MAX) else { return Ok(false) };
        self.expanding.push(cls);
        let mut empty = false;
        for f in fields {
            if self.simplify(t, &Space::Typ(f, false))? == Space::Empty {
                empty = true;
                break;
            }
        }
        self.expanding.pop();
        self.empty_fields.insert(tp, empty);
        Ok(empty)
    }
}

/// The types of the fields of case class type `tpe`, `_1`, `_2`, ... or else its case accessors
/// (a Scala 2 case class, whose `unapply` gives them); none if there are not `n` of them, any
/// number for `usize::MAX`.
fn field_types(t: &mut Typer<'_>, tpe: TypeId, n: usize) -> Option<Vec<TypeId>> {
    let fields = product_selectors(t, tpe).ok()?;
    if fields.len() == n || n == usize::MAX && !fields.is_empty() {
        return Some(fields);
    }
    let fields = accessor_types(t, tpe)?;
    (fields.len() == n || n == usize::MAX).then_some(fields)
}

/// The types of the case accessors of case class type `tpe`, as `Int` of `Some[Int]`.
fn accessor_types(t: &mut Typer<'_>, tpe: TypeId) -> Option<Vec<TypeId>> {
    let cls = t.u.class_symbol(tpe)?;
    t.complete(cls);
    let mut names: Vec<String> = Vec::new();
    for d in t.u.decls(cls).unwrap_or_default() {
        let s = t.u.symbol(d);
        if s.flags.has(CASEaccessor) && !s.name.ends_with(' ') && !names.contains(&s.name) {
            names.push(s.name.clone());
        }
    }
    names.into_iter().map(|n| extractor_member(t, tpe, &n).ok().flatten()).collect()
}

/// Whether a field of class type `tp`, not lazy, has type `Nothing` (dotty's
/// `containsUninhabitedField`), as `Some[Nothing]`, which no value has.
pub fn has_uninhabited_field(t: &mut Typer<'_>, tp: TypeId) -> bool {
    let Some(cls) = t.u.class_symbol(tp) else { return false };
    if t.u.is_module_class(cls) || t.is_term_ref(tp) {
        return false;
    }
    t.complete(cls);
    let mut names = Vec::new();
    for d in t.u.decls(cls).unwrap_or_default() {
        let s = t.u.symbol(d);
        let field = matches!(s.kind, Kind::Val | Kind::Param) || s.flags.has(CASEaccessor);
        let name = s.name.trim_end().to_owned();
        if field && !s.flags.has(LAZY) && !names.contains(&name) {
            names.push(name);
        }
    }
    names.into_iter().any(|n| {
        let field = extractor_member(t, tp, &n).ok().flatten();
        field.is_some_and(|f| t.u.is_subtype(f, NOTHING))
    })
}
