// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/config/Feature.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/ImportInfo.scala
//! Whether a language feature is enabled where typing is (dotty's `Feature.enabled`): by the
//! options, or by an import of it from `scala.language` in scope; the paths of language imports.

use super::{Recorded, Typer};
use crate::SourceUnit;
use crate::ctx::{Ctx, Level};
use names::nme;
use syntax::ast::{Ast, NodeId, Span, Tree};
use syntax::config::{Features, SourceVersion};
use syntax::parse::language_prefix;
use tasty::{NullMode, SymbolId, TypeId};

/// Refuses the files of `units` whose source version is unsupported, each with its root's span.
pub fn source_versions(ast: &Ast, units: &[&SourceUnit]) -> Vec<Recorded> {
    let refusal = |unit: &SourceUnit| {
        let what = super::check_source_version(&unit.cfg).err()?;
        Some(Recorded::new(ast.span(unit.root), what))
    };
    units.iter().filter_map(|unit| refusal(unit)).collect()
}

/// Determines the full name of `scala.language.prefix`, `scala.language` for an empty `prefix`.
fn language_object(prefix: &str) -> String {
    match prefix {
        "" => "scala.language".to_owned(),
        _ => format!("scala.language.{prefix}"),
    }
}

impl Typer<'_> {
    /// Whether feature `f`, `scala.language.name` (`name` dotted or not), is enabled in `ctx`.
    pub fn feature_enabled(&mut self, f: Features, name: &str, ctx: Ctx) -> bool {
        if self.features.contains(f) {
            return true;
        }
        let (prefix, name) = name.rsplit_once('.').unwrap_or(("", name));
        let mut level = Some(ctx.level);
        while let Some(l) = level {
            if let Level::Import(i) = *self.levels.get(l)
                && let Some(enabled) = self.mentions_feature(i, prefix, name)
            {
                return enabled;
            }
            level = self.levels.outer(l);
        }
        false
    }

    /// Whether import `i` enables (`Some(true)`) or excludes (`Some(false)`) feature `name` of
    /// `scala.language.prefix`; `None` where it does not name it or is no language import, which
    /// the names of its path decide (dotty's `mentionsFeature`).
    fn mentions_feature(&mut self, i: usize, prefix: &str, name: &str) -> Option<bool> {
        if self.is_root_import(i) {
            return None;
        }
        let Some(tree) = self.imports[i].tree() else { return self.typed_mentions_feature(i, prefix, name) };
        let Tree::Import { expr, selectors } = *self.ast.tree(tree) else { return None };
        if language_prefix(self.ast, self.names, expr)? != prefix {
            return None;
        }
        let selectors = self.ast.items(selectors).to_vec();
        let (_, rename) =
            selectors.iter().find_map(|&s| self.selector_names(s).filter(|(n, _)| n == name))?;
        Some(rename != nme::WILDCARD)
    }

    /// `mentions_feature` for import `i` of a typed path, which its path's symbol decides.
    fn typed_mentions_feature(&mut self, i: usize, prefix: &str, name: &str) -> Option<bool> {
        let info = self.import_info(i)?;
        let (qual, enabled) =
            (info.qual, info.selectors.iter().find(|s| s.name == name)?.rename != nme::WILDCARD);
        let site = self.import_site(qual)?;
        (self.object_name(site) == language_object(prefix)).then_some(enabled)
    }

    /// Refuses import path `expr` of type `qual` written as a language import but referring to
    /// another object, or referring to `scala.language` or `scala.language.experimental` but not
    /// written as a language import (dotty's `checkLegalImportPath`).
    pub fn check_language_path(&mut self, expr: NodeId, qual: TypeId) {
        match language_prefix(self.ast, self.names, expr) {
            Some(prefix) => {
                let object = self.import_site(qual).map(|s| self.object_name(s));
                if object != Some(language_object(&prefix)) {
                    self.unsupported(
                        expr,
                        "import that looks like a language import but refers to something else",
                    );
                }
            }
            None => {
                let class = self.import_site_class(qual).map(|c| self.object_name(c));
                if class.is_some_and(|c| c == language_object("") || c == language_object(nme::EXPERIMENTAL))
                {
                    self.unsupported(expr, "alias of a language import");
                }
            }
        }
    }

    /// Whether an import of a path of type `qual` is a language import: of `scala.language` or
    /// `scala.language.experimental` (dotty's `languageImport`).
    pub fn is_language_import(&mut self, qual: TypeId) -> bool {
        let object = self.import_site(qual).map(|s| self.object_name(s));
        object.is_some_and(|o| o == language_object("") || o == language_object(nme::EXPERIMENTAL))
    }

    /// The full name of object or module class `s`, without `$`.
    fn object_name(&self, s: SymbolId) -> String {
        self.u.full_name(s).replace('$', "")
    }

    /// Takes the features and source version of source file `file` of a unit of several (dotty's
    /// `CompilationUnit` settings); the file it took them from before.
    pub fn enter_file(&mut self, file: usize) -> usize {
        let outer = self.files.current;
        let Some(cfg) = self.files.cfgs.get(file).copied() else { return outer };
        self.fresh.entered = file;
        if file != outer {
            let v = cfg.source_version;
            self.features = cfg.features;
            self.dollar_names_warned = v.is_at_least(SourceVersion::V3_9);
            self.scala2 = v.is_scala2();
            self.source_version = v;
            self.u.modes.match_type_rules = super::match_type_rules(v);
            self.u.modes.distributes_and = v.enables_distribute_and();
            self.u.modes.keeps_captures = cfg.features.capture_checking();
            self.files.current = file;
        }
        outer
    }

    /// Charges the time from here on to the class defined by `id` in the file entered; the
    /// place left.
    pub fn profile_class(&mut self, id: syntax::ast::NodeId) -> tasty::Place {
        if !self.u.profiles() {
            return tasty::Place::default();
        }
        let span = self.ast.span(id);
        let bytes = span.exists().then(|| span.end() - span.start());
        self.u.profile_within(self.files.current, self.syms.by_tree[&id], bytes)
    }

    /// Counts the completion of `sym`, defined by `tree`, and charges the time from here on to
    /// its class in its file; the place left.
    pub fn profile_completion(&mut self, sym: SymbolId, tree: syntax::ast::NodeId) -> tasty::Place {
        self.u.profile.counters.completions += 1;
        if !self.u.profiles() {
            return tasty::Place::default();
        }
        let span = self.ast.span(tree);
        let file = if span.exists() { self.file_of(span) } else { self.files.current };
        self.u.profile_within(file, sym, None)
    }

    /// Makes normalized types keep capture sets if the source file `span` lies in is
    /// capture-checked, for a pass over the trees of all files.
    pub fn keep_captures_at(&mut self, span: Span) {
        if !span.exists() || self.files.cfgs.len() < 2 {
            return;
        }
        if let Some(cfg) = self.files.cfgs.get(self.file_of(span)) {
            self.u.modes.keeps_captures = cfg.features.capture_checking();
        }
    }

    /// Runs `f` with the settings of the source file of `tree`, which is typed apart from its file.
    pub fn in_file_of<R>(&mut self, tree: NodeId, f: impl FnOnce(&mut Self) -> R) -> R {
        let span = self.ast.span(tree);
        let outer = if span.exists() { self.enter_file(self.file_of(span)) } else { self.files.current };
        let r = f(self);
        self.enter_file(outer);
        r
    }

    /// How comparisons in `ctx` treat `Null`: explicit nulls, and safe without `unsafeNulls`.
    pub fn null_mode(&mut self, ctx: Ctx) -> NullMode {
        let explicit = self.explicit_nulls;
        let safe = explicit && !self.feature_enabled(Features::UNSAFE_NULLS, nme::UNSAFE_NULLS, ctx);
        NullMode { explicit, safe }
    }
}
