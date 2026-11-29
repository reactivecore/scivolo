//! Extern objects and traits: their declarations and the methods defined in Scala.

mod snippet;

use snippet::lowered;

#[test]
fn extern_trait_constructors_are_final_declarations() {
    let source = "import scala.scalanative.unsafe.*\n@extern object m extends m\n\
                  @extern trait m { def abs(x: CInt): CInt = extern }\n";
    let Some(nir) = lowered(source, "m") else { return };
    assert!(nir.contains("extern final decl @m::extern $init$ : () => unit"), "{nir}");
}

/// An extern trait's `var` declares its getter and setter under the variable's C name, and the
/// trait, which initializes it, no `$init$`.
#[test]
fn extern_trait_variables_declare_getter_and_setter() {
    let source = "import scala.scalanative.unsafe.*\n@extern object e extends e\n\
                  @extern trait e { var errno: CInt = extern }\n";
    let Some(nir) = lowered(source, "e") else { return };
    assert!(nir.contains("alwaysinline extern decl @e::extern errno : () => int"), "{nir}");
    assert!(nir.contains("alwaysinline extern decl @e::extern errno : (int) => unit"), "{nir}");
    assert!(!nir.contains("$init$"), "{nir}");
}

#[test]
fn extern_redirects_define_an_inlined_function_of_the_extern_name() {
    let source = "import scala.scalanative.unsafe.*\n@extern object libc {\n  \
                  def abs(x: CInt): CInt = extern\n  \
                  @name(\"old_abs\") def oldAbs(x: CInt): CInt = externRedirect(abs(x) + 1)\n}\n";
    let Some(nir) = lowered(source, "libc$") else { return };
    assert!(nir.contains("alwaysinline def @libc$::extern old_abs : (int) => int"), "{nir}");
    assert!(nir.contains("call[(int) => int] @libc$::extern abs"), "{nir}");
}

/// A `Unit` redirect's body is a block, whose scope is the top-level one as in its method.
#[test]
fn unit_extern_redirects_evaluate_their_body_in_the_top_level_scope() {
    let source = "import scala.scalanative.unsafe.*\n@extern object libu {\n  \
                  @name(\"scalanative_tzset\") def tzset(): Unit = extern\n  \
                  @name(\"tzset\") def _tzset(): Unit = externRedirect(tzset())\n}\n";
    let Some(nir) = lowered(source, "libu$") else { return };
    assert!(nir.contains("alwaysinline def @libu$::extern tzset : () => unit"), "{nir}");
    assert!(!nir.contains("scope 1"), "{nir}");
}
