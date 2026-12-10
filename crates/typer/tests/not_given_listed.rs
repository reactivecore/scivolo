//! `typeCheckErrors` of code whose implicit search fails on a `NotGiven` argument, listed with
//! dotty's message (Ox's `ResourceTest` and `EitherTest`, #803).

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
fn type_check_errors_of_a_not_given_alias_of_a_library() {
    let Some(actual) = typed_with(NESTED_LIBRARY_EITHER, Some("tests/not_given/lib.jar")) else { return };
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"Nesting of either blocks is not allowed\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}
