// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportInfo.scala
//! The implicits an import makes visible (dotty's `importedImplicits`).

use super::super::{Refusal, Typer};
use super::candidates::{Candidate, implicit_members, is_completing};
use super::member_names::implicit_names;
use crate::ctx::Ctx;
use names::nme;
use tasty::{SymbolId, Type, TypeId};

/// Finds the implicits import `i` makes visible, also under another name: implicit members by a
/// wildcard, both by `given`, either by name, those of an import of names only in the order it names
/// them; a wildcard import drops the names it renames. Of an
/// intersection's members of one name, those accessible at the import; `ctx` is the search's.
/// Recorded in `ImplicitMemos::imported` once no imported class is completing.
pub fn imported_implicits(t: &mut Typer<'_>, i: usize, ctx: Ctx) -> Result<Vec<Candidate>, Refusal> {
    if let Some(cands) = t.implicit_memos.imported.get(&i) {
        return Ok(cands.clone());
    }
    let Some(info) = t.import_info(i) else { return Ok(Vec::new()) };
    let qual = info.qual;
    let ctx = info.owner.map_or(ctx, |owner| ctx.with_owner(owner));
    let names: Vec<(String, String)> =
        info.selectors.iter().map(|s| (s.name.clone(), s.rename.clone())).collect();
    let Some(site) = t.import_site(qual) else { return Ok(Vec::new()) };
    let site_class = t.u.module_class(site).or_else(|| t.u.symbol(site).is_class().then_some(site));
    let sites = match site_class {
        Some(class) => vec![Site::Class(class)],
        None if t.u.symbol(site).is_package() => {
            let objects = t.u.package_objects(site);
            let objects =
                objects.map_err(|_| Refusal::gap("implicit import from an unreadable package object"))?;
            objects.into_iter().map(Site::Class).collect()
        }
        None => vec![value_site(t, qual)],
    };
    for &site in &sites {
        for (name, _) in names.iter().filter(|(n, _)| !n.is_empty() && n != nme::WILDCARD) {
            for m in site.members(t, name) {
                if is_completing(t, m) {
                    return Err(Refusal::gap("implicit search through a definition being completed"));
                }
            }
        }
    }
    let wildcard = names.iter().any(|(n, _)| n == nme::WILDCARD);
    let givens = names.iter().any(|(n, _)| n.is_empty());
    let classes: Vec<SymbolId> = sites.iter().flat_map(|s| s.classes(t)).collect();
    let settled = !classes.iter().any(|&c| is_completing(t, c));
    let mut out = Vec::new();
    let members: Vec<_> = sites.into_iter().flat_map(|s| s.implicit_members(t, ctx)).collect();
    for sym in members {
        let name = t.u.symbol(sym).name.clone();
        let given = t.u.symbol(sym).is_given();
        let excluded = (wildcard || givens) && names.iter().any(|(n, r)| *n == name && *r != name);
        let named = names.iter().any(|(n, r)| *n == name && r != nme::WILDCARD);
        let wild = if givens { t.imports_given(i, sym) } else { !given && wildcard };
        if !excluded && (named || wild) {
            out.push(Candidate::new(sym, Some(qual)));
        }
    }
    if !wildcard && !givens {
        out.sort_by_key(|c| names.iter().position(|(n, _)| *n == t.u.symbol(c.sym).name));
    }
    if settled {
        t.implicit_memos.imported.insert(i, out.clone());
    }
    Ok(out)
}

/// Whose members an import makes visible: those of a class, or of a type of no single class, as
/// `A & B`.
#[derive(Clone, Copy)]
enum Site {
    Class(SymbolId),
    Type(TypeId),
}

/// The type of value `qual` under its refinements, which add no implicit members, as its class if
/// it has one.
fn value_site(t: &mut Typer<'_>, qual: TypeId) -> Site {
    let mut tpe = t.u.widen(qual);
    while let Type::Refined(parent, ..) | Type::Rec(_, parent) = *t.u.ty(tpe) {
        tpe = parent;
    }
    t.u.class_symbol(tpe).map_or(Site::Type(tpe), Site::Class)
}

impl Site {
    /// The members named `name`.
    fn members(self, t: &mut Typer<'_>, name: &str) -> Vec<SymbolId> {
        match self {
            Site::Class(class) => t.class_members(class, name),
            Site::Type(tpe) => t.type_members(tpe, name),
        }
    }

    /// The class, or the base classes of the type.
    fn classes(self, t: &mut Typer<'_>) -> Vec<SymbolId> {
        match self {
            Site::Class(class) => vec![class],
            Site::Type(tpe) => t.u.base_classes(tpe),
        }
    }

    /// The implicit members; of a type those its members of the names of its base classes'
    /// implicits are, or if none of a name is one but one is private, the non-private members
    /// (dotty's `Type.implicitMembers`).
    fn implicit_members(self, t: &mut Typer<'_>, ctx: Ctx) -> Vec<SymbolId> {
        let tpe = match self {
            Site::Class(class) => return implicit_members(t, class, true),
            Site::Type(tpe) => tpe,
        };
        let mut names = Vec::new();
        for base in self.classes(t).into_iter().rev() {
            for name in implicit_names(t, base) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }

        let mut out = Vec::new();
        for name in names {
            let mut members = t.type_members_in(tpe, &name, ctx);
            let private = members.iter().any(|&m| t.u.symbol(m).is_private());
            members.retain(|&m| t.u.symbol(m).is_implicit());
            if members.is_empty() && private {
                members = t.non_private_members(tpe, &name);
                members.retain(|&m| t.u.symbol(m).is_implicit());
            }
            out.extend(members);
        }
        out
    }
}
