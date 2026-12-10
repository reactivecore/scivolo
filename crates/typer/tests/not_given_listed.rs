//! `typeCheckErrors` of Ox's `ResourceTest` and `EitherTest` (#803), listed with dotty's message:
//! implicit searches that fail on a `NotGiven` argument or find no given, and mismatches.

use std::path::Path;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::{dump, library_jars};

/// A given that takes a `NotGiven[Cap]`, inside a context function that gives a `Cap`.
const RESOURCE_SCOPE: &str = "import scala.annotation.implicitNotFound\nimport scala.util.NotGiven\n\
    class Cap\n\
    @implicitNotFound(\"resourceScope cannot be started here\")\nopaque type NoScope = Unit\n\
    object NoScope:\n  given noScope(using NotGiven[Cap]): NoScope = ()\n\
    def supervised[T](f: Cap ?=> T): T = f(using Cap())\n\
    def resourceScope[T](f: => T)(using NoScope): T = f\n\
    object O { def e = scala.compiletime.testing.typeCheckErrors(\"supervised { resourceScope { } }\") }\n";

/// A nested `either` whose `NotGiven` parameter carries an `implicitNotFound` message.
const NESTED_EITHER: &str = "import scala.annotation.implicitNotFound\nimport scala.util.{NotGiven, boundary}\n\
    import scala.util.boundary.Label\n\
    object either:\n  private type NotNested = NotGiven[Label[Either[Nothing, Nothing]]]\n\
    \x20 inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A)(using\n\
    \x20     @implicitNotFound(\"Nesting of either blocks is not allowed\") nn: NotNested\n\
    \x20 ): Either[E, A] = boundary(Right(body))\n\
    object O { def e = scala.compiletime.testing.typeCheckErrors(\
    \"val outer: Either[Throwable, Unit] = either { val inner: Either[String, Int] = either { 3 }; () }\") }\n";

/// A nested `either` of `tests/not_given/lib.jar`, whose `NotGiven` parameter has a private alias
/// type read from TASTy.
const NESTED_LIBRARY_EITHER: &str = "import ngl.either\n\
    object O { def e = scala.compiletime.testing.typeCheckErrors(\
    \"val outer: Either[Throwable, Unit] = either { val inner: Either[String, Int] = either { 3 }; () }\") }\n";

/// A nested `either` where a conversion of any value to a class of a package `org` is visible,
/// as ScalaTest's `convertToEqualizer`.
const NESTED_EITHER_ORG_VIEW: &str = "package org.eq\n\
    import scala.annotation.implicitNotFound\nimport scala.util.{NotGiven, boundary}\n\
    import scala.util.boundary.Label\n\
    class Equalizer[L](val left: L) { def ===(right: Any): Boolean = left == right }\n\
    trait Equals { implicit def convertToEqualizer[T](left: T): Equalizer[T] = Equalizer(left) }\n\
    object either:\n  private type NotNested = NotGiven[Label[Either[Nothing, Nothing]]]\n\
    \x20 inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A)(using\n\
    \x20     @implicitNotFound(\"Nesting of either blocks is not allowed\") nn: NotNested\n\
    \x20 ): Either[E, A] = boundary(Right(body))\n\
    object O extends Equals { def e = scala.compiletime.testing.typeCheckErrors(\
    \"val outer: Either[Throwable, Unit] = either { val inner: Either[String, Int] = either { 3 }; () }\") }\n";

/// `RESOURCE_SCOPE`'s definitions read from `tests/not_given/lib.jar`, where the opaque type is
/// not transparent.
const LIBRARY_RESOURCE_SCOPE: &str = "import ngl.*\n\
    object O { def e = scala.compiletime.testing.typeCheckErrors(\"supervised { resourceScope { } }\") }\n";

/// A missing `Ox` under a `resourceScope` whose given of an opaque type is defined in the unit:
/// Ox's `"resourceScope { forkDiscard { } }" shouldNot typeCheck`.
const FORK_IN_RESOURCE_SCOPE: &str = "import scala.annotation.implicitNotFound\nimport scala.util.NotGiven\n\
    trait RS\n@implicitNotFound(\"needs unsupervised\")\ntrait OxU extends RS\n\
    @implicitNotFound(\"needs supervised\")\ntrait Ox extends OxU\n\
    opaque type NoScope = Unit\nobject NoScope:\n  given noScope(using NotGiven[OxU]): NoScope = ()\n\
    def resourceScope[T](f: RS ?=> T)(using NoScope): T = f(using new RS {})\n\
    inline def forkDiscard[T](inline f: T)(using Ox): Unit = ()\n\
    object O { def e = scala.compiletime.testing.typeCheckErrors(\"resourceScope { forkDiscard { } }\") }\n";

/// A transparent `ok()` whose expansion's type mismatches the success type given to `either`
/// explicitly: Ox's `assertCompiles("either[Int, Int](fail1.ok())")`.
const OK_OF_ANOTHER_TYPE: &str = "import scala.compiletime.{error, summonFrom}\n\
    import scala.util.boundary\nimport scala.util.boundary.{Label, break}\n\
    object either:\n  inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A): Either[E, A] = \
    boundary(Right(body))\n\
    \x20 extension [E, A](inline t: Either[E, A])\n    transparent inline def ok(): A =\n      summonFrom {\n\
    \x20       case given boundary.Label[Either[E, Nothing]] =>\n          t match\n\
    \x20           case Left(e)  => break(Left(e))\n            case Right(a) => a\n\
    \x20       case _ => error(\"no either\")\n      }\n\
    import either.ok\n\
    object O { val fail1: Either[Int, String] = Left(1)\n\
    \x20 def e = scala.compiletime.testing.typeCheckErrors(\"either[Int, Int](fail1.ok())\") }\n";

/// `OK_OF_ANOTHER_TYPE` with `either`'s type arguments inferred from the expected type: Ox's
/// `assertCompiles("val r: Either[Int, Int] = either(fail1.ok())")`.
const OK_OF_ANOTHER_EXPECTED_TYPE: &str = "import scala.compiletime.{error, summonFrom}\n\
    import scala.util.boundary\nimport scala.util.boundary.{Label, break}\n\
    object either:\n  inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A): Either[E, A] = \
    boundary(Right(body))\n\
    \x20 extension [E, A](inline t: Either[E, A])\n    transparent inline def ok(): A =\n      summonFrom {\n\
    \x20       case given boundary.Label[Either[E, Nothing]] =>\n          t match\n\
    \x20           case Left(e)  => break(Left(e))\n            case Right(a) => a\n\
    \x20       case _ => error(\"no either\")\n      }\n\
    import either.ok\n\
    object O { val fail1: Either[Int, String] = Left(1)\n\
    \x20 def e = scala.compiletime.testing.typeCheckErrors(\"val r: Either[Int, Int] = either(fail1.ok())\") }\n";

/// `OK_OF_ANOTHER_TYPE` before a class with a default argument in a later packaging, which is not
/// completed when the code of `typeCheckErrors` is typed (Ox's `util/Trail.scala`).
const OK_BEFORE_A_PENDING_CLASS: &str = "package app {\n\
    import scala.compiletime.{error, summonFrom}\nimport scala.util.boundary\n\
    import scala.util.boundary.{Label, break}\n\
    object either {\n  inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A): Either[E, A] = \
    boundary(Right(body))\n\
    \x20 extension [E, A](inline t: Either[E, A])\n    transparent inline def ok(): A =\n      summonFrom {\n\
    \x20       case given boundary.Label[Either[E, Nothing]] =>\n          t match\n\
    \x20           case Left(e)  => break(Left(e))\n            case Right(a) => a\n\
    \x20       case _ => error(\"no either\")\n      }\n}\n\
    import either.ok\n\
    object O { val fail1: Either[Int, String] = Left(1)\n\
    \x20 def e = scala.compiletime.testing.typeCheckErrors(\"either[Int, Int](fail1.ok())\") }\n}\n\
    package other {\n  class Trail(x: Int = 1)\n}\n";

/// An `ok3()` that is not transparent, whose result type mismatches the expected type: dotty's
/// typer does not expand the call.
const OK3_OF_ANOTHER_TYPE: &str = "import scala.compiletime.summonFrom\n\
    import scala.util.boundary\nimport scala.util.boundary.Label\n\
    object either:\n  inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A): Either[E, A] = \
    boundary(Right(body))\n\
    \x20 extension [E, A](inline t: Either[E, A])\n    inline def ok3(): A =\n\
    \x20     summonFrom { case given Label[Either[E, Nothing]] => t.toOption.get }\n\
    import either.ok3\n\
    object O { val fail1: Either[Int, String] = Left(1)\n\
    \x20 def e = scala.compiletime.testing.typeCheckErrors(\"val r: Either[Int, Int] = either(fail1.ok3())\") }\n";

/// A call of an inline method that is not transparent, whose expansion would report an error, of a
/// result type other than the expected type.
const BOOM_OF_ANOTHER_TYPE: &str = "object O { inline def boom(): String = scala.compiletime.error(\"boom\")\n\
    \x20 def e = scala.compiletime.testing.typeCheckErrors(\"val x: Int = boom()\") }\n";

/// Calls of generic methods that are not inline, whose type arguments the first clause fixes to a
/// result type other than the expected type (#824).
const DOK_OF_ANOTHER_TYPE: &str = "object O { val fail1: Either[Int, String] = Left(1)\n\
    \x20 extension [E, A](t: Either[E, A]) def dok(): A = t.toOption.get\n\
    \x20 def cur[E, A](t: Either[E, A])(u: Int): A = t.toOption.get\n\
    \x20 def e = scala.compiletime.testing.typeCheckErrors(\"val x: Int = fail1.dok()\")\n\
    \x20 def c = scala.compiletime.testing.typeCheckErrors(\"val x: Int = cur(fail1)(1)\") }\n";

/// A call whose last clause takes the type parameter of its result: dotty constrains it by the
/// expected type before it types that argument.
const LATE_PARAM: &str = "object O { def f[A](x: Int)(y: A): A = y\n\
    \x20 def e = scala.compiletime.testing.typeCheckErrors(\"val x: Int = f(1)(\\\"s\\\")\") }\n";

/// A reference to an inline value of another type than the expected type, which dotty finds as
/// `(D.k : (1 : Int))`.
const INLINE_VAL_OF_ANOTHER_TYPE: &str = "object D { inline val k = 1 }\nimport D.k\n\
    object O { def e = scala.compiletime.testing.typeCheckErrors(\"val x: String = k\") }\n";

/// An `implicitNotFound` message of an anonymous `using` parameter, named `x$1`.
const ANONYMOUS_USING: &str = "@annotation.implicitNotFound(\"No Sh for ${T}\") trait Sh[T]\n\
    object O { def f(using Sh[Int]) = 1; def g = scala.compiletime.testing.typeCheckErrors(\"f\") }\n";

fn typed(code: &str) -> Option<String> {
    typed_with(code, None)
}

fn typed_with(code: &str, lib: Option<&str>) -> Option<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return None;
    }
    jars.extend(lib.map(|l| root.join(l)));
    let mut u = Universe::open(&jars).expect("the library");
    Some(dump(&mut u, &SourceFile::new("case.scala", code), &[], false, false))
}

#[test]
fn type_check_errors_of_a_negated_candidate_argument() {
    let Some(actual) = typed(RESOURCE_SCOPE) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let parts = [
        "resourceScope cannot be started here.",
        "NoScope.noScope(/* missing */summon[scala.util.NotGiven[Cap]])",
        "But no implicit values were found that match type scala.util.NotGiven[Cap].",
    ];
    assert!(parts.iter().all(|p| actual.contains(p)), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_a_found_negation_in_a_polymorphic_argument() {
    let Some(actual) = typed(NESTED_EITHER) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Nesting of either blocks is not allowed\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_beside_a_view_to_a_class_of_package_org() {
    let Some(actual) = typed(NESTED_EITHER_ORG_VIEW) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Nesting of either blocks is not allowed\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_a_negated_candidate_of_an_opaque_type_of_a_library() {
    let Some(actual) = typed_with(LIBRARY_RESOURCE_SCOPE, Some("tests/not_given/lib.jar")) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let parts = [
        "resourceScope cannot be started here.",
        "ngl.NoScope.noScope(/* missing */summon[scala.util.NotGiven[ngl.Cap]])",
    ];
    assert!(parts.iter().all(|p| actual.contains(p)), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_an_unsupplied_parameter_beside_a_unit_given_of_an_opaque_type() {
    let Some(actual) = typed(FORK_IN_RESOURCE_SCOPE) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"needs supervised\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_a_transparent_expansion_of_another_type() {
    let Some(actual) = typed(OK_OF_ANOTHER_TYPE) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Found:    String\\nRequired: Int\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_a_transparent_expansion_of_another_expected_type() {
    let Some(actual) = typed(OK_OF_ANOTHER_EXPECTED_TYPE) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Found:    String\\nRequired: Int\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_an_inline_call_of_another_type() {
    let Some(actual) = typed(OK3_OF_ANOTHER_TYPE) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Found:    String\\nRequired: Int\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_an_unexpanded_inline_call_of_another_type() {
    let Some(actual) = typed(BOOM_OF_ANOTHER_TYPE) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Found:    String\\nRequired: Int\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
    let listed = actual.matches("sym=\"scala.compiletime.testing.Error$.apply").count();
    assert_eq!(listed, 1, "typeCheckErrors with more errors: {actual}");
}

#[test]
fn type_check_errors_of_a_generic_call_of_another_type() {
    let Some(actual) = typed(DOK_OF_ANOTHER_TYPE) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Found:    String\\nRequired: Int\"";
    let columns = ["#Int:\"22\"", "#Int:\"23\""];
    let listed = actual.contains(error) && columns.iter().all(|c| actual.contains(c));
    assert!(listed, "typeCheckErrors without the errors: {actual}");
}

#[test]
fn type_check_errors_of_a_generic_call_constrained_before_its_last_argument() {
    let Some(actual) = typed(LATE_PARAM) else { return };
    let error = "#String:\"Found:    String\\nRequired: Int\"";
    assert!(!actual.contains(error), "typeCheckErrors with the result mismatch: {actual}");
}

#[test]
fn type_check_errors_of_an_inline_value_of_another_type() {
    let Some(actual) = typed(INLINE_VAL_OF_ANOTHER_TYPE) else { return };
    assert!(!actual.contains("(D.k : Int)"), "typeCheckErrors with another type than dotty's: {actual}");
}

#[test]
fn type_check_errors_before_a_class_not_completed_yet() {
    let Some(actual) = typed(OK_BEFORE_A_PENDING_CLASS) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Found:    String\\nRequired: Int\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_a_not_given_alias_of_a_library() {
    let Some(actual) = typed_with(NESTED_LIBRARY_EITHER, Some("tests/not_given/lib.jar")) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Nesting of either blocks is not allowed\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}

#[test]
fn type_check_errors_of_an_anonymous_using_parameter() {
    let Some(actual) = typed(ANONYMOUS_USING) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    assert!(actual.contains("#String:\"No Sh for Int\""), "typeCheckErrors without the error: {actual}");
}
