// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The implicits visible in a context, by nesting level, innermost first (dotty's
//! `ContextualImplicits`: `level` and `combineEligibles`).

use super::super::{Refusal, Typer};
use super::candidates::{Candidate, implicit_members, this_implicit_members};
use super::imported::imported_implicits;
use super::too_late::comes_too_late;
use crate::ctx::{Ctx, Level, LevelId};
use names::nme;
use syntax::config::SourceVersion;
use tasty::{SymbolId, Type};

/// How a level binds its implicits (dotty's `BindingPrec`).
#[derive(Clone, Copy, PartialEq)]
enum Prec {
    WildImport,
    NamedImport,
    Definition,
}

impl Prec {
    fn beats(self, other: Prec) -> bool {
        self == Prec::Definition || self == Prec::NamedImport && other == Prec::WildImport
    }
}

/// The implicits of one level, how it binds them, and the owner of its context.
struct Refs {
    cands: Vec<Candidate>,
    prec: Prec,
    owner: Option<SymbolId>,
}

/// A visible implicit and its nesting level.
type Leveled = (Candidate, u32);

/// Whether a candidate is eligible, asked with the typer.
pub type Eligible<'e, 'a> = dyn FnMut(&mut Typer<'a>, Candidate) -> bool + 'e;

impl<'a> Typer<'a> {
    /// The implicits visible in `ctx` that do not come too late (below Scala 3.4 those too),
    /// grouped by nesting level, innermost first; an inner one hides outer ones defined with its
    /// name, however an import renames them, if `eligible` accepts it, at the same level only if it
    /// binds as strongly. `Err` if seeing them needs a symbol whose completion is in progress
    /// (dotty's cyclic reference).
    pub fn contextual_implicits(
        &mut self,
        ctx: Ctx,
        eligible: &mut Eligible<'_, 'a>,
    ) -> Result<Vec<Vec<Candidate>>, Refusal> {
        let mut chain = Vec::new();
        let mut level = self.implicit_search_start(ctx);
        while let Some(l) = level {
            chain.extend(level_refs(self, l, ctx)?);
            level = self.levels.outer(l);
        }
        let mut seen: Vec<Leveled> = Vec::new();
        let mut outer: Option<(u32, Prec, Option<SymbolId>)> = None;
        let within_opaques = self.within_opaques(ctx.owner);
        for mut refs in chain.into_iter().rev() {
            if within_opaques {
                refs.cands.retain(|&c| self.eligible_in_scope(c, refs.owner, eligible));
            }
            let level = match outer {
                Some((n, _, o)) if refs.prec != Prec::Definition && o.is_some() && refs.owner == o => n,
                Some((n, ..)) => n + 1,
                None => 1,
            };
            let same_level_beaten = outer.is_some_and(|(n, p, _)| n == level && p.beats(refs.prec));
            seen = combined(self, refs.cands, seen, (level, same_level_beaten), eligible);
            outer = Some((level, refs.prec, refs.owner));
        }
        let before = seen.len();
        if self.source_version.is_at_least(SourceVersion::V3_4) {
            seen.retain(|(c, _)| !comes_too_late(self, c.sym, ctx));
        }
        if seen.len() < before && !self.source_version.is_at_least(SourceVersion::V3_6) {
            return Err(Refusal::gap("an implicit defined after the search in Scala 3.4 or 3.5"));
        }
        let mut groups: Vec<(u32, Vec<Candidate>)> = Vec::new();
        for (c, level) in seen {
            match groups.iter_mut().find(|(l, _)| *l == level) {
                Some((_, g)) => g.push(c),
                None => groups.push((level, vec![c])),
            }
        }
        groups.sort_by_key(|g| std::cmp::Reverse(g.0));
        Ok(groups.into_iter().map(|(_, g)| g).collect())
    }
}

/// `own` at `level` combined with the implicits `outer` of the levels outside it (dotty's
/// `combineEligibles`, whose `implicitName` is the name of the symbol).
fn combined<'a>(
    t: &mut Typer<'a>,
    own: Vec<Candidate>,
    outer: Vec<Leveled>,
    (level, beaten): (u32, bool),
    eligible: &mut Eligible<'_, 'a>,
) -> Vec<Leveled> {
    let mut names: Vec<String> = Vec::new();
    for &c in &own {
        let name = &t.u.symbol(c.sym).name;
        let shadows = !names.contains(name) && outer.iter().any(|(o, _)| t.u.symbol(o.sym).name == *name);
        if shadows && eligible(t, c) {
            names.push(t.u.symbol(c.sym).name.clone());
        }
    }
    let own = own.into_iter().map(|c| (c, level));
    let named_in = |t: &Typer<'_>, c: Candidate, names: &[String]| names.contains(&t.u.symbol(c.sym).name);
    if !beaten {
        return own.chain(outer.into_iter().filter(|&(c, _)| !named_in(t, c, &names))).collect();
    }

    let shadowed = names.clone();
    let mut kept_outer = Vec::new();
    for (c, l) in outer {
        if named_in(t, c, &names) {
            if l != level || !eligible(t, c) {
                continue;
            }
            names.retain(|m| *m != t.u.symbol(c.sym).name);
        }
        kept_outer.push((c, l));
    }
    own.filter(|&(c, _)| !named_in(t, c, &shadowed) || named_in(t, c, &names)).chain(kept_outer).collect()
}

/// The implicits level `l` makes visible, if any, those of a block or parameter list the last
/// defined first (dotty's `implicitDecls`); the outermost level, the root package, has
/// none, the empty package's being those of its package clause's level. A package's are seen
/// through the package, those of a package object enclosing `ctx` through its `this`; an
/// import's not selectable through its qualifier are left out (dotty's `isAccessible`).
fn level_refs(t: &mut Typer<'_>, l: LevelId, ctx: Ctx) -> Result<Option<Refs>, Refusal> {
    let owner = ctx.owner;
    let refs = match t.levels.get(l) {
        Level::Scope(entries) => {
            let entries = entries.clone();
            let owner = entries.first().and_then(|&(_, s)| t.u.symbol(s).owner);
            let cands = entries
                .into_iter()
                .rev()
                .filter(|&(_, s)| t.u.symbol(s).is_implicit())
                .map(|(_, sym)| Candidate::new(sym, None))
                .collect();
            Refs { cands, prec: Prec::Definition, owner }
        }
        &Level::Members(owner) if t.u.symbol(owner).is_class() => {
            let this = crate::defn::type_ref(t.u, owner);
            let prefix = Some(t.u.intern_type(Type::This(this)));
            let members = this_implicit_members(t, owner);
            let cands = members.into_iter().map(|sym| Candidate::new(sym, prefix)).collect();
            Refs { cands, prec: Prec::Definition, owner: Some(owner) }
        }
        &Level::Members(pkg) if pkg == t.u.root() && t.levels.outer(l).is_none() => return Ok(None),
        &Level::Members(pkg) if t.u.symbol(pkg).is_package() => {
            let members = match t.implicit_memos.packages.get(&pkg) {
                Some(members) => members.clone(),
                None => package_implicits(t, pkg)?,
            };
            let package = t.u.intern_type(Type::Package(pkg));
            let mut cands = Vec::new();
            for (c, sym) in members {
                let enclosing = std::iter::successors(Some(owner), |&o| t.u.symbol(o).owner).any(|o| o == c);
                let this = if enclosing { crate::defn::type_ref(t.u, c) } else { package };
                let prefix = Some(t.u.intern_type(Type::This(this)));
                cands.push(Candidate::new(sym, prefix));
            }
            Refs { cands, prec: Prec::Definition, owner: Some(pkg) }
        }
        Level::Members(_) => return Ok(None),
        &Level::Import(i) => {
            let mut cands = imported_implicits(t, i, ctx)?;
            cands.retain(|c| c.prefix.is_none_or(|p| t.is_selectable(c.sym, p, ctx)));
            let Some(info) = t.import_info(i) else { return Ok(None) };
            let wildcard = info.selectors.iter().any(|s| s.name == nme::WILDCARD || s.name.is_empty());
            let prec = if wildcard { Prec::WildImport } else { Prec::NamedImport };
            Refs { cands, prec, owner: info.owner }
        }
    };
    Ok((!refs.cands.is_empty()).then_some(refs))
}

/// The implicit members of the package objects of `pkg`, by their objects, recorded in
/// `ImplicitMemos::packages`.
fn package_implicits(t: &mut Typer<'_>, pkg: SymbolId) -> Result<Vec<(SymbolId, SymbolId)>, Refusal> {
    let mut members = Vec::new();
    let script =
        t.u.symbol(pkg).decls.clone().into_iter().filter(|&c| {
            t.syms.is_script(c) && crate::defn::is_named_package_object(t.u, c) && t.u.is_class(c)
        });
    let mut objects: Vec<SymbolId> = script.collect();
    let read = t.u.package_objects(pkg);
    for c in read.map_err(|_| Refusal::gap("package object that cannot be read"))? {
        if !objects.contains(&c) {
            objects.push(c);
        }
    }
    for c in objects {
        members.extend(implicit_members(t, c, true).into_iter().map(|m| (c, m)));
    }
    t.implicit_memos.packages.insert(pkg, members.clone());
    Ok(members)
}
