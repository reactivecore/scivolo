// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The `@deprecatedName`s of parameters: their checks at the definition and the names a call
//! may give its arguments.

use crate::ctx::Ctx;
use crate::typer::Typer;
use names::nme;
use rustc_hash::FxHashMap;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::Category;
use tasty::{Kind, NameId, SymbolId};

const DEPRECATED_NAME: &str = "scala.deprecatedName";

/// The `@deprecatedName` of a parameter: the old name, `<none>` if not given, and the version,
/// empty if not given.
pub struct DeprecatedName {
    name: String,
    since: String,
}

/// The names that pick the parameters of a clause in a call: each parameter's name, and the
/// `@deprecatedName`s of the parameters of the method's first value clause, by parameter name.
pub struct ParamNames {
    /// The parameters' names, in order.
    pub names: Vec<String>,
    deprecated: FxHashMap<String, DeprecatedName>,
}

impl ParamNames {
    /// The deprecated name of parameter `p`, if it has one (dotty's `alternative`).
    pub fn alternative(&self, p: &str) -> Option<&str> {
        self.deprecated.get(p).map(|d| d.name.as_str())
    }

    /// Whether argument name `usage` names parameter `p`, by its name or deprecated name (dotty's
    /// `isMatchedBy`).
    pub fn is_matched_by(&self, p: &str, usage: &str) -> bool {
        p == usage || self.alternative(p) == Some(usage)
    }
}

impl Typer<'_> {
    /// Names the parameters `params` of a clause of method `meth` for the arguments `args` of a
    /// call; reads the deprecated names only if an argument is named.
    pub fn param_names(&mut self, meth: Option<SymbolId>, params: &[NameId], args: &[NodeId]) -> ParamNames {
        let names = params.iter().map(|&n| self.u.name(n).to_owned()).collect();
        let deprecated = match meth {
            Some(m) if args.iter().any(|&a| self.arg_name(a).is_some()) => self.deprecated_names(m),
            _ => FxHashMap::default(),
        };
        ParamNames { names, deprecated }
    }

    /// Collects the `@deprecatedName`s of the parameters of the first value clause with
    /// parameters of method `m`, by parameter name (dotty's `deprecatedNames` of `reorder`).
    fn deprecated_names(&mut self, m: SymbolId) -> FxHashMap<String, DeprecatedName> {
        let mut out = FxHashMap::default();
        for p in self.first_clause_params(m) {
            if !self.u.is_annotated(p, DEPRECATED_NAME) {
                continue;
            }
            let mut args = self.u.annotation_literals(p, DEPRECATED_NAME).into_iter();
            let name = args.next().flatten().unwrap_or_else(|| nme::NO_NAME.to_owned());
            let since = args.next().flatten().unwrap_or_default();
            out.insert(self.u.symbol(p).name.clone(), DeprecatedName { name, since });
        }
        out
    }

    /// The parameters of the first value clause with parameters of method `m`.
    fn first_clause_params(&mut self, m: SymbolId) -> Vec<SymbolId> {
        if let Some(clauses) = self.syms.param_clauses.get(&m) {
            return clauses.iter().find(|c| !c.is_empty()).cloned().unwrap_or_default();
        }
        let info = self.u.info(m);
        let clauses = self.u.method_clauses(info);
        let Some((_, first)) = clauses.iter().find(|(_, ps)| !ps.is_empty()) else { return Vec::new() };
        let first: Vec<&str> = first.iter().map(|&(n, _)| self.u.name(n)).collect();
        let decls = self.u.symbol(m).decls.iter().copied();
        decls
            .filter(|&p| {
                let s = self.u.symbol(p);
                s.kind == Kind::Param && first.contains(&s.name.as_str())
            })
            .collect()
    }

    /// Warns of argument name `usage` at `span` picking parameter `p` if `p` has a deprecated
    /// name: `naming parameter x is deprecated` if `usage` is `p` and the deprecated name is `p`
    /// or not given, `the parameter name old is deprecated: use neu instead` if `usage` is the
    /// deprecated name (dotty's `checkDeprecationOf`).
    pub fn check_deprecation_of(&mut self, names: &ParamNames, (p, usage): (&str, &str), span: Span) {
        let Some(d) = names.deprecated.get(p) else { return };
        let since = if d.since.is_empty() { String::new() } else { format!(" (since {})", d.since) };
        let text = if (d.name == p || d.name == nme::NO_NAME) && p == usage {
            format!("naming parameter {usage} is deprecated{since}")
        } else if d.name == usage {
            format!("the parameter name {usage} is deprecated{since}: use {p} instead")
        } else {
            return;
        };
        let (start, end, point) = (span.start(), span.end(), span.point());
        self.diags.conditional_warning_at(Category::Deprecation, start, end, point, text, None);
    }

    /// Refuses parameter clause `params` of a method if a `@deprecatedName` repeats a name of an
    /// earlier parameter or deprecated name, or a parameter repeats an earlier deprecated name
    /// (dotty's `typedDefDef` checks).
    pub fn check_deprecated_names(&mut self, params: &[SymbolId]) {
        if !params.iter().any(|&p| self.u.is_annotated(p, DEPRECATED_NAME)) {
            return;
        }
        let mut seen: Vec<String> = Vec::new();
        for &p in params {
            let name = self.u.symbol(p).name.clone();
            let tree = self.syms.param_trees.get(&p).copied();
            if seen.contains(&name)
                && let Some(tree) = tree
            {
                self.unsupported(tree, "parameter name equal to a deprecated name");
            }
            let annots: Vec<(NodeId, Ctx)> =
                self.syms.annotation_trees.iter().filter(|a| a.0 == p).map(|a| (a.1, a.2)).collect();
            for (annot, ctx) in annots {
                if self
                    .annotation_class(annot, ctx)
                    .is_none_or(|(c, _)| self.u.full_name(c) != DEPRECATED_NAME)
                {
                    continue;
                }
                let deprecated = match self.deprecated_name_arg(annot) {
                    Some(arg) => self.string_value(arg).unwrap_or_default(),
                    None => nme::NO_NAME.to_owned(),
                };
                if seen.contains(&deprecated) {
                    self.unsupported(annot, "deprecated parameter name equal to another name");
                }
                seen.push(deprecated);
            }
            seen.push(name);
        }
    }

    /// The `name` argument of `@deprecatedName` annotation `annot`: its first positional argument
    /// or the one named `name`.
    fn deprecated_name_arg(&self, annot: NodeId) -> Option<NodeId> {
        let Tree::Apply { args, .. } = *self.ast.tree(annot) else { return None };
        let args = self.ast.items(args);
        args.iter().copied().find(|&a| match *self.ast.tree(a) {
            Tree::NamedArg { name, .. } => self.text(name.name) == nme::NAME,
            _ => a == args[0],
        })
    }
}
