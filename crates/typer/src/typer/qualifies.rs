// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Which found bindings count (dotty's `qualifies` and `checkNoOuterDefs` in `findRef`): members
//! of the empty package only from inside it, inherited members only if nothing outside shadows
//! them differently.

use super::find_ref::Name;
use super::idents::Found;
use super::{Refusal, Typer};
use crate::ctx::{Ctx, Level, LevelId, Mode};
use crate::defn::ref_type;
use syntax::ast::Tree;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// `found` at level `l` without the members of the empty package if `ctx` is in another
    /// package or `l` is the outermost level; the root package stands for both, the outermost
    /// level for the root package only; for an extractor's name, none of methods with
    /// parameters only; for an extension method's, its extension methods. In the empty package its
    /// definitions precede the packages of the same name, as the method for `def java(x: Int) = x`.
    pub fn qualifying(&mut self, mut found: Found, l: LevelId, ctx: Ctx) -> Option<Found> {
        let root = self.u.root();
        if matches!(*self.levels.get(l), Level::Members(o) if o == root) {
            match self.levels.outer(l).is_none() || self.enclosing_package(ctx.owner) != root {
                true => found.syms.retain(|&s| self.u.symbol(s).kind == Kind::Package),
                false => self.drop_shadowed_packages(&mut found.syms),
            }
        }
        if ctx.mode.is(Mode::EXTRACTOR) && found.syms.iter().all(|&s| self.is_real_method(s)) {
            return None;
        }
        self.extensions_only(found, ctx)
    }

    /// Drops from `syms`, the members of one name of the root package, the package beside a
    /// definition of the empty package, also beside a class with a constructor proxy: `java(4)` for
    /// `class java(i: Int)`.
    fn drop_shadowed_packages(&mut self, syms: &mut Vec<SymbolId>) {
        let is_package = |t: &Self, s: SymbolId| t.u.symbol(s).kind == Kind::Package;
        let Some(&package) = syms.iter().find(|&&s| is_package(self, s)) else { return };

        let name = self.u.symbol(package).name.clone();
        let beside = self.u.decls_named(self.u.root(), name.as_str());
        let has_proxy = beside.iter().any(|&d| self.syms.is_script(d) && self.has_constructor_companion(d));
        if has_proxy || syms.iter().any(|&s| !is_package(self, s)) {
            syms.retain(|&s| !is_package(self, s));
        }
    }

    /// Finds the members named `name`, types if `is_type`, that a selection on a value of type
    /// `prefix` sees; of the root package the package only, if there is one of that name, as for
    /// `_root_.scala` beside `val scala = 1` in the empty package.
    pub fn selected_members(
        &mut self,
        prefix: TypeId,
        (name, is_type): (&str, bool),
        ctx: Ctx,
    ) -> Vec<SymbolId> {
        let mut syms = self.type_members_in(prefix, name, ctx);
        syms.retain(|&s| self.u.is_type_symbol(s) == is_type);
        if syms.len() > 1 && self.u.package_of(prefix) == Some(self.u.root()) {
            let package = syms.iter().copied().find(|&s| self.u.symbol(s).kind == Kind::Package);
            syms = package.map_or(syms, |p| vec![p]);
        }
        syms
    }

    /// Whether `syms` has a symbol the source file being typed defines (dotty's
    /// `isDefinedInCurrentUnit`), or one of the unit without a definition tree.
    pub fn in_unit(&self, syms: &[SymbolId]) -> bool {
        syms.iter().filter(|s| self.syms.flags.contains_key(s)).any(|s| match self.syms.def_trees.get(s) {
            Some(&tree) => self.file_of(self.ast.span(tree)) == self.files.current,
            None => true,
        })
    }

    /// Whether `classes` are members of package level `l` that other units define, whose
    /// constructor proxies an inner import's binding precedes (dotty's `PackageClause` precedence).
    pub fn defined_by_other_units(&self, l: LevelId, classes: &[SymbolId]) -> bool {
        let package =
            matches!(*self.levels.get(l), Level::Members(o) if self.u.symbol(o).kind == Kind::Package);
        package && !self.in_unit(classes)
    }

    /// Finds the class named `text` that gets a constructor proxy past the type aliases and other
    /// types of that name that shadow it, as `Trees.InferredTypeTree` of `import Trees.*` under
    /// `import tpd.*`, whose alias of that name gets no constructor proxy, or `class Text` of
    /// `import p.*` beside `import q.Text` of a trait.
    pub fn proxy_class(&mut self, text: &str, ctx: Ctx) -> Option<(Option<tasty::TypeId>, SymbolId)> {
        let ctx = ctx.with_mode(ctx.mode.with(Mode::PROXY_CLASS));
        let found = self.find_ref(text, true, ctx).ok().flatten()?;
        found.syms.first().map(|&c| (found.prefix, c))
    }

    /// Determines whether `found` is a member of an error, as every name an import of an
    /// erroneous path supplies.
    pub fn is_error_found(&self, found: &Found) -> bool {
        found.syms.is_empty() && found.prefix.is_some_and(|p| *self.u.ty(p) == Type::Error)
    }

    /// `found` without its symbols other than extension methods if `ctx` looks for those, other
    /// than classes with constructor proxies if it looks for the class of one.
    pub fn extensions_only(&self, mut found: Found, ctx: Ctx) -> Option<Found> {
        if self.is_error_found(&found) {
            return Some(found);
        }
        if ctx.mode.is(Mode::EXTENSION_METHOD) {
            found.syms.retain(|&s| self.u.symbol(s).flags.has(tasty::tags::EXTENSION));
        }
        if ctx.mode.is(Mode::PROXY_CLASS) {
            found.syms.retain(|&s| self.needs_constructor_proxies(s));
        }
        (!found.syms.is_empty()).then_some(found)
    }

    /// Whether `s` is a method with parameters (dotty's `isRealMethod`).
    fn is_real_method(&mut self, s: SymbolId) -> bool {
        if self.u.symbol(s).kind != Kind::Def {
            return false;
        }
        if let Some(&def) = self.syms.def_trees.get(&s) {
            return matches!(*self.ast.tree(def), Tree::DefDef { paramss, .. } if !self.ast.clause_items(paramss).is_empty());
        }
        let info = self.u.info(s);
        matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. })
    }

    /// Whether `s` is a method whose first term parameter clause is neither `using` nor
    /// `implicit`, as `def New(tpt: Tree)(using Context)`.
    pub fn takes_explicit_args(&mut self, s: SymbolId) -> bool {
        if !self.is_real_method(s) {
            return false;
        }
        let Some(&def) = self.syms.def_trees.get(&s) else {
            let info = self.u.info(s);
            let info = self.u.poly(info).map_or(info, |p| p.result);
            return self.u.method(info).is_some_and(|m| !m.implicit);
        };
        let Tree::DefDef { paramss, .. } = *self.ast.tree(def) else { return false };
        let clauses = self.ast.clause_items(paramss);
        let first = clauses
            .iter()
            .map(|&c| self.ast.items(c).first().copied())
            .find(|p| p.is_none_or(|p| !matches!(self.ast.tree(p), Tree::TypeDef { .. })));
        let Some(first) = first else { return false };
        let modifiers = first.and_then(|p| self.ast.mods_of(p));
        !modifiers.is_some_and(|m| self.ast.modifiers(m).is(syntax::ast::flags::GIVEN_OR_IMPLICIT))
    }

    /// Whether the term `found`, shadowed by a constructor proxy, makes a call of the proxy
    /// ambiguous (dotty's `checkNotShadowed`): a method or a term with an `apply` method, its own
    /// or the constructor proxies of its companion class, outside the empty package.
    pub fn shadows_proxy(&mut self, found: &Found, ctx: Ctx) -> bool {
        let root = self.u.root();
        for &s in &found.syms {
            let sym = self.u.symbol(s);
            if sym.owner == Some(root) && sym.kind != Kind::Package {
                continue;
            }
            if sym.kind == Kind::Def {
                return true;
            }
            let tpe = crate::defn::ref_type(self.u, found.prefix, s);
            let class = self.u.module_class(s).and_then(|m| self.u.companion_class(m));
            if self.members_found_in(tpe, names::nme::APPLY, false, ctx).is_some()
                || class.is_some_and(|c| self.needs_constructor_proxies(c))
            {
                return true;
            }
        }
        false
    }

    /// Whether `found` at class members level `l` refers only to members the class inherits.
    pub fn is_inherited(&self, l: LevelId, found: &Found) -> bool {
        let Level::Members(cls) = *self.levels.get(l) else { return false };
        self.u.symbol(cls).kind == Kind::Class
            && found.syms.iter().all(|&s| self.u.symbol(s).owner != Some(cls))
    }

    /// Checks that no scope or class from class members level `l` outward, up to the first
    /// package, declares `name` differently from the inherited `found`; `l`'s class declares it
    /// where `found` is a member of its self type that a member of the class does not override.
    pub fn check_no_outer_defs(
        &mut self,
        l: LevelId,
        found: &Found,
        name: Name,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        let (mut level, extension) = (Some(l), ctx.mode.is(Mode::EXTENSION_METHOD));
        while let Some(o) = level {
            let competing = match *self.levels.get(o) {
                Level::Members(p) if self.u.symbol(p).kind == Kind::Package => return Ok(()),
                Level::Members(c) if self.u.symbol(c).kind == Kind::Class => {
                    let decls = self.u.decls_named(c, name.text).into_iter();
                    let syms: Vec<SymbolId> = decls
                        .filter(|&s| self.u.is_type_symbol(s) == name.is_type)
                        .filter(|&s| !extension || self.u.symbol(s).is_extension())
                        .collect();
                    Some(Found { prefix: Some(crate::defn::owner_prefix(self.u, c)), syms, import: None })
                }
                _ => self.defined(o, name, ctx),
            };
            if let Some(outer) = competing
                && !outer.syms.is_empty()
                && !self.same_term_or_type(&outer, found)
            {
                return Err(Refusal::gap("ambiguous reference: inherited and defined outside"));
            }
            level = self.levels.outer(o);
        }
        Ok(())
    }

    /// Whether one of `outer` is among `found`, or refers to what `found`'s only symbol does: the
    /// same stable path, or an equal type with one of them an alias (dotty's `sameTermOrType`).
    fn same_term_or_type(&mut self, outer: &Found, found: &Found) -> bool {
        outer.syms.iter().any(|&s| {
            if found.syms.contains(&s) {
                return true;
            }
            let [t] = found.syms[..] else { return false };
            let (p, q) = (ref_type(self.u, outer.prefix, s), ref_type(self.u, found.prefix, t));
            let equal = |t: &mut Self, a, b| t.u.is_subtype(a, b) && t.u.is_subtype(b, a);
            if !self.u.is_type_symbol(s) {
                return self.is_stable_member(s) && self.is_stable_member(t) && equal(self, p, q);
            }
            let aliases = self.u.alias_of(s).is_some() || self.u.alias_of(t).is_some();
            aliases && {
                let (a, b) = (self.u.dealias(p), self.u.dealias(q));
                equal(self, a, b)
            }
        })
    }
}
