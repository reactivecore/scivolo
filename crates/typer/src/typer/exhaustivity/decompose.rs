// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The parts a type splits into and the fields of a case class (dotty's `decompose`,
//! `signature`).

use super::space::{Prod, Space, is_sub};
use super::{Exhaustivity, Res, Unsupported};
use crate::typer::Typer;
use crate::typer::extractor_members::{extractor_member, product_selectors};
use crate::typer::implicits::synthesis::mirrors::children::child_type;
use tasty::tags::{ABSTRACT, CASEaccessor, FALSEconst, LAZY, SEALED, TRAIT, TRUEconst, UNITconst};
use tasty::{Kind, NOTHING, SymbolId, Type, TypeId};

/// The class whose values `true` and `false` decompose.
const BOOLEAN: &str = "scala.Boolean";
/// The class whose one value `()` decomposes.
const UNIT: &str = "scala.Unit";

impl Exhaustivity {
    /// Splits the values of `tp` into the spaces of its parts (dotty's `decompose`): a union into
    /// its operands, `Boolean` into `true` and `false`, `Unit` into `()`, a sealed abstract class
    /// or trait into its children (sealed abstract children by theirs), an object by its value,
    /// a class with type arguments as they fit `tp`, as `Some[Int]` of `Option[Int]`; an abstract
    /// type by its upper bound. `None` for a type without parts. Refuses an intersection, a Java
    /// enum, a sealed class nested in a class or with local children, and children whose type
    /// arguments `tp` does not determine.
    pub fn decompose(&mut self, t: &mut Typer<'_>, tp: TypeId) -> Res<Option<Vec<Space>>> {
        if let Some(parts) = self.decomposed.get(&tp) {
            return Ok(parts.clone().map(|ps| ps.into_iter().map(|p| Space::Typ(p, true)).collect()));
        }
        let parts = self.parts(t, tp)?;
        self.decomposed.insert(tp, parts.clone());
        Ok(parts.map(|ps| ps.into_iter().map(|p| Space::Typ(p, true)).collect()))
    }

    /// Whether `tp` decomposes into no parts.
    pub fn is_uninhabited(&mut self, t: &mut Typer<'_>, tp: TypeId) -> Res<bool> {
        Ok(self.decompose(t, tp)?.is_some_and(|ps| ps.is_empty()))
    }

    /// The parts `decompose` splits `tp` into.
    fn parts(&mut self, t: &mut Typer<'_>, tp: TypeId) -> Res<Option<Vec<TypeId>>> {
        self.step()?;
        let tp = t.dealiased(tp);
        let constant = |t: &mut Typer<'_>, tag| t.u.intern_type(Type::Constant(tag, 0));
        match *t.u.ty(tp) {
            Type::And(..) | Type::Flexible(_) => return Err(Unsupported),
            Type::Or(a, b, _) => return Ok(Some(vec![a, b])),
            Type::Constant(..) | Type::Str(_) | Type::TermRef(..) => return Ok(None),
            Type::Sym(_, s) if t.u.symbol(s).kind.is_term() => return Ok(None),
            _ => {}
        }
        if let Some((_, s)) = t.u.sym_ref(tp).filter(|&(_, s)| !t.u.is_class(s)) {
            return self.bound_parts(t, s);
        }
        let Some(cls) = t.u.class_symbol(tp) else { return Err(Unsupported) };
        if t.u.has_full_name(cls, BOOLEAN) {
            return Ok(Some(vec![constant(t, TRUEconst), constant(t, FALSEconst)]));
        }
        if t.u.has_full_name(cls, UNIT) {
            return Ok(Some(vec![constant(t, UNITconst)]));
        }
        if t.u.is_java_enum(cls) {
            return Err(Unsupported);
        }
        let flags = t.u.symbol(cls).flags;
        if !flags.has(SEALED) || !(flags.has(ABSTRACT) || flags.has(TRAIT)) {
            return Ok(None);
        }
        self.children(t, cls, tp)
    }

    /// The parts of abstract type or type parameter `s`: those of its upper bound.
    fn bound_parts(&mut self, t: &mut Typer<'_>, s: SymbolId) -> Res<Option<Vec<TypeId>>> {
        let info = t.u.info(s);
        match t.u.bounds(info) {
            Some((_, hi)) if hi != NOTHING => self.parts(t, hi),
            _ => Ok(None),
        }
    }

    /// The types of the children of sealed class `cls` as they fit `tp`, those of sealed abstract
    /// children by their own children; `None` if one is anonymous.
    fn children(&mut self, t: &mut Typer<'_>, cls: SymbolId, tp: TypeId) -> Res<Option<Vec<TypeId>>> {
        if !t.u.is_static_symbol(cls) {
            return Err(Unsupported);
        }
        let mut leaves = Vec::new();
        if t.sealed_children(cls).map_err(|_| Unsupported)?.is_empty() || !leaf_children(t, cls, &mut leaves)?
        {
            return Ok(None);
        }
        let mut parts = Vec::new();
        for c in leaves {
            let child = child_type(t, c, tp, None).map_err(|_| Unsupported)?;
            if !is_sub(t, child, tp) {
                if has_abstract_part(t, tp) {
                    return Err(Unsupported);
                }
                continue;
            }
            if !has_uninhabited_field(t, child) {
                parts.push(child);
            }
        }
        Ok(Some(parts))
    }

    /// Product `p` with the fields of case class type `scrutinee` as its arguments and `tpe` as
    /// its type (dotty's `signature` of a synthetic `unapply`); refuses a class whose `_1`, `_2`,
    /// ... do not match the pattern's arguments.
    pub fn expand(&mut self, t: &mut Typer<'_>, tpe: TypeId, scrutinee: TypeId, p: &Prod) -> Res<Prod> {
        self.step()?;
        let mut fields = product_selectors(t, scrutinee).map_err(|_| Unsupported)?;
        if fields.len() != p.args.len() {
            fields = accessor_types(t, scrutinee)?;
        }
        if fields.len() != p.args.len() {
            return Err(Unsupported);
        }
        let args = fields.into_iter().map(|f| Space::Typ(f, false)).collect();
        Ok(Prod { tpe, fun: p.fun, args })
    }
}

/// The types of the case accessors of case class type `tpe`, as `Int` of `Some[Int]`, for a
/// class without `_1`, `_2`, ... (a Scala 2 case class, whose `unapply` gives them).
fn accessor_types(t: &mut Typer<'_>, tpe: TypeId) -> Res<Vec<TypeId>> {
    let Some(cls) = t.u.class_symbol(tpe) else { return Err(Unsupported) };
    t.complete(cls);
    let mut names: Vec<String> = Vec::new();
    for d in t.u.decls(cls).unwrap_or_default() {
        let s = t.u.symbol(d);
        if s.flags.has(CASEaccessor) && !s.name.ends_with(' ') && !names.contains(&s.name) {
            names.push(s.name.clone());
        }
    }
    let mut types = Vec::new();
    for n in names {
        let found = extractor_member(t, tpe, &n).map_err(|_| Unsupported)?;
        types.push(found.ok_or(Unsupported)?);
    }
    Ok(types)
}

/// Whether `tp` refers to a type parameter or an abstract type, which dotty's
/// `approximateParent` widens to let more children fit.
fn has_abstract_part(t: &mut Typer<'_>, tp: TypeId) -> bool {
    t.u.any_part(tp, &mut |u, part| match *u.ty(part) {
        Type::Param(..) => true,
        Type::Sym(_, s) => matches!(u.symbol(s).kind, Kind::TypeParam | Kind::Type),
        _ => false,
    })
}

/// Whether a field of class type `tp`, not lazy, has type `Nothing` (dotty's
/// `containsUninhabitedField`), as `Some[Nothing]`, which no value has.
fn has_uninhabited_field(t: &mut Typer<'_>, tp: TypeId) -> bool {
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

/// Collects the children of sealed class `c` into `out` in their order, those of sealed abstract
/// children by their own children (dotty's `getChildren`); `false` if one is anonymous.
fn leaf_children(t: &mut Typer<'_>, c: SymbolId, out: &mut Vec<SymbolId>) -> Res<bool> {
    let children = t.sealed_children(c).map_err(|_| Unsupported)?;
    for child in children {
        if t.u.symbol(child).name.contains("$anon") {
            return Ok(false);
        }
        if child == c || t.u.is_local(child) {
            return Err(Unsupported);
        }
        let f = t.u.symbol(child).flags;
        if t.u.is_class(child) && f.has(SEALED) && (f.has(ABSTRACT) || f.has(TRAIT)) {
            if !leaf_children(t, child, out)? {
                return Ok(false);
            }
        } else {
            out.push(child);
        }
    }
    Ok(true)
}
