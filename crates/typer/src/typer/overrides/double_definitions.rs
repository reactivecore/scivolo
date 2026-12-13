// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Two members of a class that match (dotty's `Checking.checkNoDoubleDeclaration`).

use super::super::{Refusal, Typer};
use super::OverrideChecks;
use crate::namer::checks::DOUBLE_DEFINITION;
use crate::symbols::Syms;
use names::name_kinds;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::diag::Message;
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// The errors dotty reports for the methods of `own`, the class's declarations, that match
    /// with the same erased parameters, as `def f(x: List[Int])` and `def f(x: List[String])`,
    /// for two values or a value and a parameterless method of one name, but for default
    /// getters once an error was reported, and for a method with default arguments overloading
    /// another with some, each at its span; refused where two of them match only once value
    /// classes are erased.
    pub fn double_definition(
        &self,
        t: &mut Typer<'_>,
        own: &[SymbolId],
    ) -> Result<Vec<(Span, Message)>, Refusal> {
        let terms = |s: &&SymbolId| matches!(t.u.symbol(**s).kind, Kind::Def | Kind::Val);
        let defs: Vec<SymbolId> = own.iter().filter(terms).copied().collect();
        defs.iter().for_each(|&d| t.complete_erased_classes(d));
        let mut errors = Vec::new();
        let mut defaults_reported = Vec::new();
        for (k, &a) in defs.iter().enumerate() {
            let name = t.u.symbol(a).name.clone();
            for &b in &defs[..k] {
                if name != t.u.symbol(b).name {
                    continue;
                }
                let reported = !errors.is_empty() || t.diags.has_errors();
                let getter = name.contains(name_kinds::DEFAULT_GETTER);
                if self.matching_pair(t, a, b)
                    && !(getter && reported)
                    && !super::is_erroneous(t, a)
                    && !super::is_erroneous(t, b)
                {
                    let methods = [a, b].iter().all(|&m| t.u.symbol(m).kind == Kind::Def);
                    if methods && [a, b].iter().any(|&m| t.u.erased_method_value(m) != t.u.erased_method(m)) {
                        return Err(DOUBLE_DEFINITION);
                    }
                    let synthetic = t.syms.flags_of(a).is(f::SYNTHETIC);
                    let (decl, previous) = if synthetic { (b, a) } else { (a, b) };
                    let message = self.double_definition_error(t, decl, previous);
                    errors.push((self.decl_span(t, decl), message));
                }
                let defaults = |d| defaults_reported.contains(&d);
                if !defaults(a)
                    && !defaults(b)
                    && has_default_args(&t.syms, a)
                    && has_default_args(&t.syms, b)
                {
                    errors.push(default_args_error(t, a).ok_or(DOUBLE_DEFINITION)?);
                    defaults_reported.push(a);
                }
            }
        }
        Ok(errors)
    }

    /// Whether members `a` and `b` of the class, of one name, match as dotty's
    /// `matchesSameStatic` takes them: two methods with the same erased parameters, both
    /// static or not, or two values or a value and a parameterless method.
    fn matching_pair(&self, t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
        match (t.u.symbol(a).kind, t.u.symbol(b).kind) {
            (Kind::Def, Kind::Def) => {
                t.is_scala_static(a) == t.is_scala_static(b)
                    && t.same_member(self.site, a, b)
                    && t.u.erased_method(a).0 == t.u.erased_method(b).0
            }
            (Kind::Def, _) => t.is_nullary(a),
            (_, Kind::Def) => t.is_nullary(b),
            _ => true,
        }
    }
}

/// Dotty's error for method `def`, which has default arguments, overloading another with some,
/// at the name of `def`; `None` for a method without a definition tree.
fn default_args_error(t: &mut Typer<'_>, def: SymbolId) -> Option<(Span, Message)> {
    let tree = *t.syms.def_trees.get(&def)?;
    let point = t.ast.span(tree).point();
    let described = t.syms.described(t.u, def);
    let text = format!("two or more overloaded variants of {described} have default arguments");
    Some((Span::new(point, point, point), Message { text, id: None }))
}

/// Whether method `def` of the unit has a parameter with a default argument.
fn has_default_args(syms: &Syms, def: SymbolId) -> bool {
    let clauses = syms.param_clauses.get(&def);
    clauses.into_iter().flatten().flatten().any(|p| syms.flags.get(p).is_some_and(|fl| fl.is(f::HAS_DEFAULT)))
}
