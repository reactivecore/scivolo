// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ElimErasedValueType.scala
//! Members with the same run-time name and erased signature (dotty's
//! `ElimErasedValueType.checkNoClashes`).

use super::super::Typer;
use super::OverrideChecks;
use super::context_result_clashes::ComparedPairs;
use crate::symbols::{Completion, Syms};
use names::nme;
use rustc_hash::FxHashSet;
use syntax::ast::{Ast, Tree};
use tasty::tags::{ERASED, INLINE, MACRO, PRIVATE};
use tasty::{Erased, Kind, SymbolId, Type, Universe};

/// The annotation that gives a method with a repeated parameter a forwarder taking an array.
const VARARGS: &str = "scala.annotation.varargs";

/// The erased parameter types and result type of a method.
pub type ErasedMethod = (Vec<Erased>, Erased);

impl OverrideChecks {
    /// Reports dotty's `DoubleDefinition` (E120) for two members of the same name at run time and
    /// the same erased signature that do not match, the first pair of a class among `pairs`:
    ///
    /// - two of the class, as `def f(x: List[Int])` and `def f(x: List[String])`, at the later one;
    ///   at once where their signatures alone are equal, as for `def f(x: Array[Meters])` and
    ///   `def f(x: Array[Double])` with value class `Meters` of a `Double`;
    /// - one of the class and an inherited one, as `@targetName("f") def g: Int` over `def f: Int`,
    ///   or two inherited ones (`inherited_clash`), at the class.
    ///
    /// Methods with context function results are compared as their class files have them:
    /// `def a: Int ?=> Int = 7` clashes with `def a(x: Int): Int`.
    pub fn name_clash(&self, t: &mut Typer<'_>, pairs: &mut ComparedPairs) {
        let decls = t.u.symbol(self.cls).decls.clone();
        let own: Vec<SymbolId> = decls.into_iter().filter(|&d| at_run_time(t.u, d)).collect();
        own.iter().for_each(|&d| t.complete_erased_classes(d));

        if let Some((a, b)) = own_clash(t, pairs, &own) {
            let span = self.decl_span(t, a);
            let message = self.double_definition_error(t, a, b);
            return match pairs.context_results {
                true => t.refchecks_error(span, message),
                false if t.u.erased_method(a) == t.u.erased_method(b) => t.name_clash_error(span, message),
                false => t.error_at(span, message),
            };
        }

        let clash = self.clash_with_inherited(t, pairs, &own).or_else(|| self.inherited_clash(t, pairs));
        if let Some((decl, previous)) = clash {
            let message = self.double_definition_error(t, decl, previous);
            t.name_clash_error(self.span, message);
        }
    }

    /// Determines the first inherited member, nearest base class first, that a member of `own`, the
    /// class's, has the run-time name and erased signature of but does not match, or whose
    /// `@varargs` forwarder it does; after that member.
    fn clash_with_inherited(
        &self,
        t: &mut Typer<'_>,
        pairs: &mut ComparedPairs,
        own: &[SymbolId],
    ) -> Option<(SymbolId, SymbolId)> {
        let own_names: FxHashSet<String> = own.iter().map(|&d| t.u.symbol(d).run_name().to_owned()).collect();
        for &b in &self.bases {
            let inherited = t.u.symbol(b).decls.clone();
            for m in inherited {
                if has_pending_annotations(&t.syms, t.ast, m) {
                    t.complete(m);
                }
                if !own_names.contains(t.u.symbol(m).run_name()) || !at_run_time(t.u, m) {
                    continue;
                }
                for &d in own {
                    let same_name = t.u.symbol(m).name == t.u.symbol(d).name;
                    let defs = [m, d].iter().all(|&s| t.u.symbol(s).kind == Kind::Def);
                    if same_name && !defs || t.u.symbol(m).run_name() != t.u.symbol(d).run_name() {
                        continue;
                    }
                    t.complete(m);
                    t.complete_erased_classes(m);
                    if !pairs.contain(t, m, d) || !pairs.same_name(t, m, d) {
                        continue;
                    }
                    let erased = pairs.erasure(t, d);
                    if signature(t, pairs, m) == signature(t, pairs, d)
                        && (!same_name || !self.matches_after_elim_repeated(t, d, m))
                        || varargs_forwarder(t.u, m).is_some_and(|f| f == erased)
                    {
                        return Some((d, m));
                    }
                }
            }
        }
        None
    }

    /// Whether member `d` of the class matches inherited member `m` with a repeated parameter
    /// `T*` read as `Seq[T]`, as both are seen after `ElimRepeated`; a Java method's `Object`
    /// parameter matches `Any`, and its generic array parameter `T[]` matches `Array[T & Object]`.
    pub fn matches_after_elim_repeated(&self, t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
        let java = t.is_java_method(m);
        let site = self.matching_site(t);
        t.u.info_matches_in_refchecks(site, d, m, (false, java)) || java && t.same_member(self.site, d, m)
    }
}

/// Determines the first two members of `own`, a class's, of one run-time name and erased signature,
/// the later one first.
fn own_clash(t: &mut Typer<'_>, pairs: &mut ComparedPairs, own: &[SymbolId]) -> Option<(SymbolId, SymbolId)> {
    for (k, &a) in own.iter().enumerate() {
        for &b in &own[..k] {
            if t.u.symbol(a).run_name() == t.u.symbol(b).run_name()
                && t.is_scala_static(a) == t.is_scala_static(b)
                && (!pairs.context_results && signatures_alone_equal(t, a, b)
                    || pairs.contain(t, a, b)
                        && pairs.same_name(t, a, b)
                        && signature(t, pairs, a) == signature(t, pairs, b))
                && !super::is_erroneous(t, a)
                && !super::is_erroneous(t, b)
            {
                return Some((a, b));
            }
        }
    }
    None
}

/// Whether methods `a` and `b` of a class have equal signatures but other erasures, an error of
/// typing also for `def f(x: Array[Meters]): Int ?=> Int` and `def f(x: Array[Double]): Int ?=> Int`.
fn signatures_alone_equal(t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
    let typed = ComparedPairs::default();
    t.u.erased_method(a) != t.u.erased_method(b) && signature(t, &typed, a) == signature(t, &typed, b)
}

/// Whether script symbol `s` is not completed yet and its definition has annotations, one of
/// which may give it a run-time name.
fn has_pending_annotations(syms: &Syms, ast: &Ast, s: SymbolId) -> bool {
    let Some(&Completion::Pending { tree, .. }) = syms.completions.get(&s) else { return false };
    let (Tree::ValDef { mods, .. } | Tree::DefDef { mods, .. }) = *ast.tree(tree) else {
        return false;
    };
    !ast.items(ast.modifiers(mods).annotations).is_empty()
}

/// The erasure of the forwarder taking an array that `@varargs` method `m` with one parameter
/// list gets, as `v(i: Array[Int])` for `@varargs def v(i: Int*)`, if its elements are of a class
/// (dotty's `ElimRepeated.addVarArgsForwarder`).
fn varargs_forwarder(u: &mut Universe, m: SymbolId) -> Option<ErasedMethod> {
    if !u.is_annotated(m, VARARGS) {
        return None;
    }
    let mut info = u.info(m);
    if let Type::Poly { result, .. } = *u.ty(info) {
        info = result;
    }
    let Type::Method { params, .. } = *u.ty(info) else { return None };
    let &(_, last) = u.params_of(params).last()?;
    let (_, &[elem]) = u.applied(last)? else { return None };
    u.class_symbol(elem)?;
    let (mut erased_params, result) = u.erased_method(m);
    let element = u.erase(elem);
    *erased_params.last_mut()? = Erased::Array(Box::new(element));
    Some((erased_params, result))
}

/// Erases method `s`, compared in `pairs`, as its signature names it (`sig_erasure`), as
/// `(Double[])Double` for `def total(ms: Array[Meters]): Double` with
/// `class Meters(val value: Double) extends AnyVal`.
fn signature(t: &mut Typer<'_>, pairs: &ComparedPairs, s: SymbolId) -> ErasedMethod {
    let (params, result) = pairs.erasure(t, s);
    let params = params.into_iter().map(|p| t.u.sig_erasure(p)).collect();
    (params, t.u.sig_erasure(result))
}

/// Whether member `s` is a method or value with a run-time name in its class.
pub fn at_run_time(u: &Universe, s: SymbolId) -> bool {
    let sym = u.symbol(s);
    let absent = [PRIVATE, INLINE, ERASED, MACRO].iter().any(|&f| sym.flags.has(f));
    matches!(sym.kind, Kind::Def | Kind::Val) && sym.name != nme::CONSTRUCTOR && !absent
}
