// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/JUnitBootstrappers.scala
//! The bootstrapper's `tests` and `invokeTest`, which list and run the tests.

use super::super::lazy_trees::{block, call, if_, local, method, val_def};
use super::super::prep_js_interop::class_literal;
use super::{INSTANCE, TEST, constructor_of, known, new_method};
use crate::definitions::type_ref;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

const IGNORE: &str = "org.junit.Ignore";
const TEST_METADATA: &str = "org.scalajs.junit.TestMetadata";
const NO_SUCH_METHOD: &str = "java.lang.NoSuchMethodException";
const FUTURE: &str = "scala.concurrent.Future";
const SUCCESS: &str = "scala.util.Success";
const STRING: &str = "java.lang.String";
/// The `@Test` parameter naming the exception a test is to throw.
const EXPECTED: &str = "expected";
/// The `@Test` parameter giving a test's time limit.
const TIMEOUT: &str = "timeout";

/// `def tests(): Array[TestMetadata]`, the name, whether `@Ignore`d and the `@Test` annotation
/// of each of `tests` (dotty's `genTests`).
pub fn tests(l: &mut Lower, class: SymbolId, tests: &[SymbolId], span: Span) -> Result<TNodeId> {
    let metadata = known(l, TEST_METADATA, span)?;
    let annotation = known(l, TEST, span)?;
    let (string, boolean) = (known(l, STRING, span)?, l.defs.boolean);
    let metadata_ctor = constructor_of(l, metadata, &[string, boolean, annotation], span)?;
    let mut annotations = Vec::new();
    for &t in tests {
        let args = annotation_args(l, t)?;
        let types: Vec<_> = args.iter().map(|&a| l.tpd.tpe(a)).collect();
        let classes: Vec<SymbolId> = types
            .into_iter()
            .filter_map(|t| {
                let wide = l.u.widen(t);
                l.u.class_symbol(wide)
            })
            .collect();
        annotations.push((constructor_of(l, annotation, &classes, span)?, args));
    }
    let metadata_type = type_ref(l.u, metadata);
    let array = l.u.class_ref(tasty::defn::ARRAY);
    let array = l.u.intern_applied(array, &[metadata_type]);
    let sym = new_method(l, class, "tests", &[], array);
    let def = l.forwarding_def(sym, Span::NONE, |l, _, _| {
        let elems: Vec<TNodeId> = tests
            .iter()
            .zip(&annotations)
            .map(|(&t, (annotation_ctor, args))| {
                let name = tasty::encode(&l.u.symbol(t).name);
                let name = l.string_literal(&name);
                let ignored = l.u.is_annotated(t, IGNORE);
                let ignored = l.boolean_literal(ignored);
                let new_annotation = l.new_(annotation, Span::NONE);
                let annotation = call(l, new_annotation, *annotation_ctor, args);
                let new_metadata = l.new_(metadata, Span::NONE);
                call(l, new_metadata, metadata_ctor, &[name, ignored, annotation])
            })
            .collect();
        let elems = l.tpd.list(&elems);
        let elemtpt = l.type_tree(metadata_type, Span::NONE);
        let literal = l.tpd.node(Tree::SeqLiteral { elems, elemtpt }, Span::NONE, Some(array), None);
        l.positioned(literal)
    });
    Ok(l.positioned(def))
}

/// Determines the arguments of the `@Test` annotation of test `t` for its constructor (dotty's
/// `mappedArguments`): `classOf[E]` for `expected = classOf[E]`, the literal of
/// `timeout = <literal>`. Reports dotty's error on another named argument and on a positional
/// `classOf[E]`, and leaves it out; refuses any other argument.
fn annotation_args(l: &mut Lower, t: SymbolId) -> Result<Vec<TNodeId>> {
    let annots = l.tpd.annotations(t).to_vec();
    let test = annots
        .into_iter()
        .find(|&a| l.u.class_symbol(l.tpd.tpe(a)).is_some_and(|c| l.u.full_name(c) == TEST));
    let Some(Tree::Apply { args, .. }) = test.map(|a| l.tpd.tree(a).clone()) else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for arg in l.tpd.items(args).to_vec() {
        let mapped = match *l.tpd.tree(arg) {
            Tree::NamedArg { name, arg: value } => match (l.names.text(name.name), l.tpd.tree(value).clone())
            {
                (EXPECTED, Tree::ClassLiteral { tpe }) => Some(class_literal(l, tpe)),
                (EXPECTED, Tree::TypeApply { args, .. }) => {
                    let first = l.tpd.items(args).first().copied();
                    first.map(|a| l.tpd.tpe(a)).map(|tpe| class_literal(l, tpe))
                }
                (TIMEOUT, Tree::Literal { .. }) => {
                    let n = l.tpd.get(value);
                    let (tree, span, tpe) = (n.tree.clone(), n.span, n.tpe);
                    Some(l.tpd.node(tree, span, tpe, None))
                }
                _ => None,
            },
            _ => None,
        };
        let Some(mapped) = mapped else {
            let shown = match *l.tpd.tree(arg) {
                Tree::NamedArg { name, .. } => l.names.text(name.name).to_owned(),
                Tree::ClassLiteral { tpe } => format!("classOf[{}]", l.u.show_user(tpe)),
                Tree::TypeApply { fun, args }
                    if l.tpd.sym(fun).is_some_and(|f| l.u.symbol(f).name == names::nme::CLASS_OF) =>
                {
                    let tpe = l.tpd.tpe(l.tpd.items(args)[0]);
                    format!("classOf[{}]", l.u.show_user(tpe))
                }
                _ => return unsupported(l.tpd.span(arg), "an argument of the JUnit @Test annotation"),
            };
            let what =
                format!("{shown} is an unsupported argument for the JUnit @Test annotation in this position");
            l.report_error(l.tpd.span(arg), what);
            continue;
        };
        out.push(mapped);
    }
    Ok(out)
}

/// `def invokeTest(instance: Object, name: String): Future`, running the test `name` on
/// `instance`, a `test`, else throwing `NoSuchMethodException` (dotty's `genInvokeTest`).
pub fn invoke_test(
    l: &mut Lower,
    class: SymbolId,
    test: SymbolId,
    tests: &[SymbolId],
    span: Span,
) -> Result<TNodeId> {
    let (future, success) = (known(l, FUTURE, span)?, known(l, SUCCESS, span)?);
    let (successful, apply) =
        (module_method(l, future, "successful", span)?, module_method(l, success, "apply", span)?);
    let exception = known(l, NO_SUCH_METHOD, span)?;
    let string = known(l, STRING, span)?;
    let exception_ctor = constructor_of(l, exception, &[string], span)?;
    let any_equals = method(l, l.u.defn().any, "equals", span)?;
    let (object, string_type, future_type) =
        (type_ref(l.u, l.u.defn().object), type_ref(l.u, string), type_ref(l.u, future));
    let sym = new_method(l, class, "invokeTest", &[(INSTANCE, object), ("name", string_type)], future_type);
    let mut invocations = Vec::new();
    for &t in tests {
        let info = l.u.info(t);
        let result = l.u.result_type(info);
        invocations.push(match l.u.class_symbol(result) {
            Some(c) if c == l.u.defn().unit => Some((successful, apply)),
            Some(c) if c == future => None,
            _ => return unsupported(span, "JUnit test must have Unit return type"),
        });
    }
    let def = l.forwarding_def(sym, Span::NONE, |l, args, _| {
        let test_type = type_ref(l.u, test);
        let cast_instance = local(l, sym, "castInstance", test_type, false);
        let instance = l.copy_ident(args[0]);
        let cast = l.as_instance(instance, test_type);
        let cast = l.positioned(cast);
        let val = val_def(l, cast_instance, cast);
        let name = l.copy_ident(args[1]);
        let new = l.new_(exception, Span::NONE);
        let exception = call(l, new, exception_ctor, &[name]);
        let mut next = l.throw_(exception);
        for (&t, &unit) in tests.iter().zip(&invocations).rev() {
            let literal = tasty::encode(&l.u.symbol(t).name);
            let literal = l.string_literal(&literal);
            let name = l.copy_ident(args[1]);
            let cond = call(l, literal, any_equals, &[name]);
            let instance = l.ident(cast_instance, Span::NONE);
            let invocation = call(l, instance, t, &[]);
            let thenp = match unit {
                Some((successful, apply)) => {
                    let boxed = l.ident(l.defs.boxed_unit_unit, Span::NONE);
                    let success = l.static_call(apply, &[boxed]);
                    let future = l.static_call(successful, &[success]);
                    block(l, &[invocation], future)
                }
                None => invocation,
            };
            next = if_(l, cond, thenp, next, future_type);
        }
        block(l, &[val], next)
    });
    Ok(l.positioned(def))
}

/// Method `name` of the companion object of class `class`.
fn module_method(l: &mut Lower, class: SymbolId, name: &str, span: Span) -> Result<SymbolId> {
    let module = l.u.companion_module(class).and_then(|m| l.u.module_class(m));
    let Some(module) = module else {
        return unsupported(span, format!("{} without its object", l.u.full_name(class)));
    };
    method(l, module, name, span)
}
