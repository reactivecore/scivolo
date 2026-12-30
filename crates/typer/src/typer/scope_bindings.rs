// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/DidYouMean.scala
//! The bindings dotty's "did you mean" hint of `MissingIdent` considers (dotty's
//! `DidYouMean.inScopeCandidates`, `memberCandidates`).

use super::Typer;
use super::java_classes::java_classes;
use crate::ctx::{Ctx, Level};
use names::nme;
use tasty::tags::{GIVEN, PRIVATE, SYNTHETIC};
use tasty::{Kind, SymbolId, TypeId};

/// The bindings in scope with their prefixes, those an import renames under their imported names and
/// those beside the givens an import selects, as `x` of `import O.given`, the names left out of them,
/// the names of members an import does not make visible, and names that may be bound in ways not
/// known.
#[derive(Default)]
pub struct Bindings {
    pub found: Vec<(String, SymbolId, Option<TypeId>)>,
    pub renamed: Vec<(String, SymbolId, Option<TypeId>)>,
    pub left_out: Vec<String>,
    pub hidden: Vec<String>,
    pub unknown: Vec<String>,
}

impl Typer<'_> {
    /// The bindings of all levels of `ctx`; `None` where they are not all known. The members of a
    /// named package right outside an import are unknown names: dotty's hint skips that package
    /// unless something else lies between (`nextInteresting`).
    pub fn bindings(&mut self, ctx: Ctx) -> Option<Bindings> {
        let mut b = Bindings::default();
        let mut level = Some(ctx.level);
        let mut after_import = false;
        while let Some(l) = level {
            let in_import =
                std::mem::replace(&mut after_import, matches!(self.levels.get(l), Level::Import(_)));
            match self.levels.get(l) {
                &Level::Members(p)
                    if in_import && p != self.u.root() && self.u.symbol(p).kind == Kind::Package =>
                {
                    let mut members = Bindings::default();
                    self.member_bindings(p, None, &mut members)?;
                    b.unknown.extend(members.found.into_iter().map(|(n, ..)| n));
                    b.unknown.append(&mut members.unknown);
                    b.left_out.append(&mut members.left_out);
                }
                Level::Scope(entries) => {
                    for (n, s) in entries.clone() {
                        let sym = self.u.symbol(s);
                        match sym.name == nme::CONSTRUCTOR || sym.flags.has(SYNTHETIC) {
                            true => b.left_out.push(n),
                            false => b.found.push((n, s, None)),
                        }
                    }
                }
                &Level::Members(c) => self.member_bindings(c, None, &mut b)?,
                &Level::Import(i) => self.import_bindings(i, &mut b)?,
            }
            level = self.levels.outer(l);
        }
        Some(b)
    }

    /// Adds the bindings import `i` makes visible to `b`, a renamed one under its imported name as
    /// dotty's `likeSpaced` gives it, its new name left out.
    fn import_bindings(&mut self, i: usize, b: &mut Bindings) -> Option<()> {
        if self.unimported(i).is_some() {
            return None;
        }
        let info = self.import_info(i)?;
        let qual = info.qual;
        let wildcard = info.selectors.iter().any(|s| s.name == nme::WILDCARD);
        let givens = info.selectors.iter().any(|s| s.name.is_empty());
        let selectors: Vec<(String, String)> =
            info.selectors.iter().map(|s| (s.name.clone(), s.rename.clone())).collect();
        let site = self.import_site_class(qual)?;
        let mut members = Bindings::default();
        self.member_bindings(site, Some(qual), &mut members)?;
        b.left_out.append(&mut members.left_out);
        b.unknown.append(&mut members.unknown);
        for (n, s, p) in members.found {
            let excluded = selectors.iter().any(|(name, rename)| *name == n && rename != name);
            let given = givens && self.u.symbol(s).flags.has(GIVEN);
            let mut bound = (wildcard || given) && !excluded;
            if bound {
                b.found.push((n.clone(), s, p));
            }
            for (_, rename) in selectors.iter().filter(|(name, _)| *name == n) {
                if *rename == n {
                    b.found.push((n.clone(), s, p));
                    bound = true;
                } else if rename != nme::WILDCARD {
                    b.renamed.push((n.clone(), s, p));
                    b.left_out.push(rename.clone());
                    bound = true;
                }
            }
            match bound {
                true => {}
                false if givens && !excluded => b.renamed.push((n, s, p)),
                false => b.hidden.push(n),
            }
        }
        Some(())
    }

    /// Adds the members of package or class `site` that dotty's hint considers to `b`, with
    /// prefix `prefix` (dotty's `memberCandidates`); those of a package's package objects are
    /// left out, as they are no declarations of the package.
    fn member_bindings(&mut self, site: SymbolId, prefix: Option<TypeId>, b: &mut Bindings) -> Option<()> {
        let package = self.u.symbol(site).kind == Kind::Package;
        let owners = match package {
            true => vec![site],
            false => self.known_own_bases(site)?,
        };
        if package {
            let full = self.u.full_name(site);
            b.unknown.extend(java_classes(&full).map(str::to_owned));
        }
        for owner in owners {
            for d in self.u.decls(owner).ok()? {
                if package && self.is_named_package_object(d) {
                    let inner = self.u.decls(d).ok()?;
                    b.left_out.extend(inner.iter().map(|&m| self.u.symbol(m).name.clone()));
                }
                let s = self.u.symbol(d);
                match s.name == nme::CONSTRUCTOR || s.flags.has(SYNTHETIC) || s.flags.has(PRIVATE) {
                    true => b.left_out.push(s.name.clone()),
                    false => b.found.push((s.name.clone(), d, prefix)),
                }
            }
        }
        Some(())
    }
}
