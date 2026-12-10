//! `typeCheckErrors` of a missing member of a class with a base class of a package `org`, which
//! dotty lists with its suggestion (#803).

use std::path::Path;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::{dump, library_jars};

/// A class of the root package whose base class is of package `org.base`.
const ORG_BASE: &str = "package org.base { class Base { def hello: Int = 1 } }\n\
    class Cell extends org.base.Base\n\
    object O { val c = new Cell; def e = scala.compiletime.testing.typeCheckErrors(\"c.helo\") }\n";

#[test]
fn type_check_errors_of_a_member_close_to_one_of_a_base_class_of_package_org() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return;
    }
    let mut u = Universe::open(&jars).expect("the library");
    let actual = dump(&mut u, &SourceFile::new("case.scala", ORG_BASE), &[], false, false);
    assert!(!actual.starts_with("== "), "{}", actual.lines().next().unwrap_or_default());
    let error = "#String:\"value helo is not a member of Cell - did you mean c.hello?\"";
    assert!(actual.contains(error), "typeCheckErrors without the error: {actual}");
}
