// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportInfo.scala
//! The implicits an import makes visible (dotty's `importedImplicits`).

use super::super::{Refusal, Typer};
use super::candidates::{Candidate, implicit_members, is_completing};
use names::nme;
use tasty::{SymbolId, Type, TypeId};

/// Finds the implicits import `i` makes visible, also under another name: implicit members by a
/// wildcard, both by `given`, either by name; a wildcard import drops the names it renames.
/// Recorded in `ImplicitMemos::imported` once no imported class is completing.
pub fn imported_implicits(t: &mut Typer<'_>, i: usize) -> Result<Vec<Candidate>, Refusal> {
    if let Some(cands) = t.implicit_memos.imported.get(&i) {
        return Ok(cands.clone());
    }
    let Some(info) = t.import_info(i) else { return Ok(Vec::new()) };
    let qual = info.qual;
    let names: Vec<(String, String)> =
        info.selectors.iter().map(|s| (s.name.clone(), s.rename.clone())).collect();
    let Some(site) = t.import_site(qual) else { return Ok(Vec::new()) };
    let class_of_value = |t: &mut Typer<'_>| {
        let widened = t.u.widen(qual);
        refined_class(t, widened)
    };
    let classes = match t
        .u
        .module_class(site)
        .or_else(|| t.u.symbol(site).is_class().then_some(site))
        .or_else(|| class_of_value(t))
    {
        Some(class) => vec![class],
        None if t.u.symbol(site).is_package() => {
            let objects = t.u.package_objects(site);
            objects.map_err(|_| Refusal::gap("implicit import from an unreadable package object"))?
        }
        None if t.u.symbol(site).is_term() => {
            return Err(Refusal::gap("implicit import from a value of no class type"));
        }
        None => return Ok(Vec::new()),
    };
    for &class in &classes {
        for (name, _) in names.iter().filter(|(n, _)| !n.is_empty() && n != nme::WILDCARD) {
            for m in t.class_members(class, name) {
                if is_completing(t, m) {
                    return Err(Refusal::gap("implicit search through a definition being completed"));
                }
            }
        }
    }
    let wildcard = names.iter().any(|(n, _)| n == nme::WILDCARD);
    let givens = names.iter().any(|(n, _)| n.is_empty());
    let settled = !classes.iter().any(|&c| is_completing(t, c));
    let mut out = Vec::new();
    let members: Vec<_> = classes.into_iter().flat_map(|c| implicit_members(t, c, true)).collect();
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
    if settled {
        t.implicit_memos.imported.insert(i, out.clone());
    }
    Ok(out)
}

/// The class of `tpe` under its refinements if they refine only members of it, as the type of a
/// value of an anonymous class has them.
fn refined_class(t: &mut Typer<'_>, mut tpe: TypeId) -> Option<SymbolId> {
    let mut names = Vec::new();
    loop {
        match *t.u.ty(tpe) {
            Type::Refined(parent, name, _) => {
                names.push(name);
                tpe = parent;
            }
            Type::Rec(_, inner) => tpe = inner,
            _ => break,
        }
    }
    let class = t.u.class_symbol(tpe)?;
    let names: Vec<String> = names.into_iter().map(|n| t.u.name(n).to_owned()).collect();
    names.iter().all(|n| !t.class_members(class, n).is_empty()).then_some(class)
}
