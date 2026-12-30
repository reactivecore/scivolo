// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/DidYouMean.scala
//! The names dotty's "did you mean" hints may suggest, of either kind (dotty's `DidYouMean`).

use super::Typer;
use super::java_classes::java_classes;
use crate::ctx::{Ctx, Level};
use tasty::{Kind, SymbolId, Type, TypeId};

/// The root packages of the JDK's modules.
pub const JDK_ROOTS: [&str; 8] = ["apple", "com", "java", "javax", "jdk", "netscape", "org", "sun"];

/// The members of `Any`, `AnyRef` and the JDK's `Object`.
pub const OBJECT_MEMBERS: &str = "== != ## equals hashCode toString getClass isInstanceOf asInstanceOf eq ne \
    synchronized notify notifyAll wait clone finalize";

/// The Java classes whose members are known: the universe's or `OBJECT_MEMBERS`.
pub const KNOWN_JAVA: [&str; 3] = ["java.lang.Object", "java.lang.Comparable", "java.io.Serializable"];

impl Typer<'_> {
    /// Collects the names `near` keeps of all bindings dotty's hint may suggest in `ctx`, and more;
    /// `None` where they are not all known, as with members of the JDK.
    pub fn candidates(&mut self, ctx: Ctx, near: &dyn Fn(&str) -> bool) -> Option<Vec<String>> {
        let mut names = self.hint_names.of_symbols(self.u, &self.syms, near);
        names.extend(OBJECT_MEMBERS.split_whitespace().filter(|n| near(n)).map(str::to_owned));
        let mut sites = vec![self.u.root()];
        let mut level = Some(ctx.level);
        while let Some(l) = level {
            match self.levels.get(l) {
                Level::Scope(entries) => {
                    names.extend(entries.iter().filter(|(n, _)| near(n)).map(|(n, _)| n.clone()));
                }
                &Level::Members(owner) => sites.push(owner),
                &Level::Import(i) => {
                    let info = self.import_info(i)?;
                    names.extend(info.selectors.iter().map(|s| s.rename.clone()));
                    let qual = info.qual;
                    sites.push(self.import_site_class(qual)?);
                }
            }
            level = self.levels.outer(l);
        }
        for site in sites {
            self.member_names(site, &mut names)?;
            names.retain(|n| near(n));
        }
        names.extend(self.hint_names.of_trees((self.ast, self.unit), self.names, near));
        Some(names)
    }

    /// The package or class whose members an import of a path of type `qual` makes visible.
    pub fn import_site_class(&mut self, qual: TypeId) -> Option<SymbolId> {
        if let Some(p) = self.u.package_of(qual) {
            return Some(p);
        }
        match *self.u.ty(qual) {
            Type::Sym(_, s) if self.u.symbol(s).kind == Kind::Package => Some(s),
            Type::Sym(_, s) if self.u.symbol(s).flags.has(tasty::tags::OBJECT) => self.u.module_class(s),
            _ => {
                let widened = self.u.widen(qual);
                self.u.class_symbol(widened)
            }
        }
    }

    /// Adds the names of the members of package or class `site` to `names`; `None` for members
    /// of the JDK the universe may not know, or of an export clause.
    pub fn member_names(&mut self, site: SymbolId, names: &mut Vec<String>) -> Option<()> {
        let full = self.u.full_name(site);
        if self.u.symbol(site).kind == Kind::Package {
            if site == self.u.root() {
                names.extend(JDK_ROOTS.iter().map(|&n| n.to_owned()));
            } else if is_jdk(&full) && full != "java.lang" {
                return None;
            }
            names.extend(java_classes(&full).map(str::to_owned));
            let decls = self.u.decls(site).ok()?;
            for d in decls {
                names.push(self.u.symbol(d).name.clone());
                if self.is_named_package_object(d) {
                    self.decl_names(d, names)?;
                }
            }
            return Some(());
        }
        self.known_own_bases(site)?.into_iter().try_for_each(|base| self.decl_names(base, names))
    }

    /// Lists the base classes of class `site` as `known_own_bases` does; `None` also if one has a
    /// self type, whose members `site` may have besides.
    pub fn known_bases(&mut self, site: SymbolId) -> Option<Vec<SymbolId>> {
        let bases = self.known_own_bases(site)?;
        (!bases.iter().any(|&b| self.declares_self_type(b))).then_some(bases)
    }

    /// The linearization of class `site`, completed, JDK classes as their class files declare
    /// them; `None` if the universe may not know the members they declare.
    pub fn known_own_bases(&mut self, site: SymbolId) -> Option<Vec<SymbolId>> {
        self.complete(site);
        let bases = self.u.linearization(site);
        for &base in &bases {
            self.complete(base);
            let full = self.u.full_name(base);
            let unknown_parent = self.u.parents(base).into_iter().any(|p| self.u.class_symbol(p).is_none());
            let jdk_class =
                crate::protected_access::in_jdk_package(self.u, base) || self.u.is_from_jdk_jars(base);
            let jdk =
                jdk_class && is_jdk(&full) && !KNOWN_JAVA.contains(&&*full) && !self.u.is_jdk_viewed(base);
            if unknown_parent || jdk || self.has_exports(base) {
                return None;
            }
        }
        Some(bases)
    }

    fn decl_names(&mut self, s: SymbolId, names: &mut Vec<String>) -> Option<()> {
        let decls = self.u.decls(s).ok()?;
        names.extend(decls.iter().map(|&d| self.u.symbol(d).name.clone()));
        Some(())
    }
}

/// Whether full name `full` is in a root package of the JDK.
pub fn is_jdk(full: &str) -> bool {
    JDK_ROOTS.contains(&full.split('.').next().unwrap_or_default())
}
