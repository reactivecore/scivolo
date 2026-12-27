// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The fields of a case class as spaces (dotty's `signature`, `expandCaseClass`,
//! `containsUninhabitedField`).

use super::space::{Covers, Prod, Space};
use super::{Exhaustivity, Res, Unsupported};
use crate::symbols::Completion;
use crate::typer::Typer;
use crate::typer::extractor_members::{extractor_member, product_selectors};
use names::nme;
use syntax::ast::Tree;
use tasty::tags::{ABSTRACT, CASEaccessor, LAZY, TRAIT};
use tasty::{Kind, NOTHING, SymbolId, Type, TypeId};

impl Exhaustivity {
    /// Product `p` with the values its `unapply` gives for type `scrutinee` as its arguments, the
    /// fields of a case class or the parts of a custom extractor's result, and `tpe` as its type
    /// (dotty's `signature`); refuses if they do not match the pattern's arguments in number.
    pub fn expand(&mut self, t: &mut Typer<'_>, tpe: TypeId, scrutinee: TypeId, p: &Prod) -> Res<Prod> {
        self.step()?;
        let fields = match p.fun.covers {
            Covers::Result(result) => result_parts(t, result, p.args.len()),
            _ => {
                let class_type = self.unapplied_type(t, scrutinee, p)?;
                field_types(t, class_type, p.args.len())
            }
        };
        let fields = fields.ok_or(Unsupported)?;
        let args = fields.into_iter().map(|f| Space::Typ(f, false)).collect();
        Ok(Prod { tpe, fun: p.fun, args })
    }

    /// The case class type product `p`'s `unapply` takes a value of type `scrutinee` as:
    /// `scrutinee`, but for the reachability check `maximal_class_type` of one that is no applied
    /// type, as `C[?] & T`.
    fn unapplied_type(&mut self, t: &mut Typer<'_>, scrutinee: TypeId, p: &Prod) -> Res<TypeId> {
        let tp = t.dealiased(scrutinee);
        if !self.reachability || t.u.applied(tp).is_some() {
            return Ok(scrutinee);
        }
        let owner = t.u.symbol(p.fun.sym).owner;
        let class = owner.and_then(|o| t.u.companion_class(o)).ok_or(Unsupported)?;
        Ok(if t.u.type_params(class).is_empty() { scrutinee } else { t.maximal_class_type(class, tp) })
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

/// The types of the `n` values a custom extractor's result of type `result` gives its argument
/// patterns: none for a `Boolean`, a product's `_1`, `_2`, ..., else its `get` or the parts of
/// that; none if there are not `n`.
fn result_parts(t: &mut Typer<'_>, result: TypeId, n: usize) -> Option<Vec<TypeId>> {
    let boolean = t.boolean();
    if t.u.is_subtype(result, boolean) {
        return (n == 0).then(Vec::new);
    }
    let mut parts = product_selectors(t, result).ok()?;
    if parts.is_empty() {
        let get = extractor_member(t, result, nme::GET).ok()??;
        parts = if n == 1 { vec![get] } else { product_selectors(t, get).ok()? };
    }
    (parts.len() == n).then_some(parts)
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

/// Finds the types of the case accessors of case class type `tpe`, as `Int` of `Some[Int]`.
pub fn accessor_types(t: &mut Typer<'_>, tpe: TypeId) -> Option<Vec<TypeId>> {
    let cls = t.u.class_symbol(tpe)?;
    complete_unless_completing(t, cls);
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
/// `containsUninhabitedField`), as `Some[Nothing]`, which no value has; a wildcard type has values. Refuses, while a type is
/// inferred, a class with a field whose type is inferred and not known yet, as `val n = tag` of a
/// child whose `tag` matches on it.
pub fn has_uninhabited_field(t: &mut Typer<'_>, tp: TypeId) -> Res<bool> {
    let Some(cls) = t.u.class_symbol(tp) else { return Ok(false) };
    if t.u.is_module_class(cls) || t.is_term_ref(tp) {
        return Ok(false);
    }
    complete_unless_completing(t, cls);
    let mut names = Vec::new();
    for d in t.u.decls(cls).unwrap_or_default() {
        let s = t.u.symbol(d);
        let field = matches!(s.kind, Kind::Val | Kind::Param) || s.flags.has(CASEaccessor);
        if !field || s.flags.has(LAZY) {
            continue;
        }
        if may_lead_back(t, d) {
            return Err(Unsupported);
        }
        let name = s.name.trim_end().to_owned();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Ok(names.into_iter().any(|n| {
        let field = extractor_member(t, tp, &n).ok().flatten();
        field.is_some_and(|f| !matches!(t.u.ty(f), Type::Wildcard(_)) && t.u.is_subtype(f, NOTHING))
    }))
}

/// Completes `s` unless its info is being computed.
pub fn complete_unless_completing(t: &mut Typer<'_>, s: SymbolId) {
    if !is_completing(t, s) {
        t.complete(s);
    }
}

/// Whether completing field `d` may need an info being computed: `d`'s own, or one that typing
/// `d`'s right-hand side, when its type is inferred, may need while another type is inferred.
fn may_lead_back(t: &Typer<'_>, d: SymbolId) -> bool {
    match t.syms.completions.get(&d) {
        Some(Completion::Completing(_)) => true,
        Some(&Completion::Pending { tree, .. }) if !t.syms.completing.is_empty() => match *t.ast.tree(tree) {
            Tree::ValDef { tpt, .. } | Tree::DefDef { tpt, .. } => t.is_inferred_tpt(tpt),
            _ => false,
        },
        _ => false,
    }
}

/// Whether the info of `s` is being computed.
fn is_completing(t: &Typer<'_>, s: SymbolId) -> bool {
    matches!(t.syms.completions.get(&s), Some(Completion::Completing(_)))
}
