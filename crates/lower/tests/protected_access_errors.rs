//! Protected members of a self type in another package have no class hosting their accessor.

use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

/// The errors of compiling `text` alone with the text each starts at, none without the library jars.
fn errors(text: &str) -> Option<Vec<(String, String)>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    let mut u = Universe::open(&jars).unwrap();
    let source = SourceFile::new("case.scala", text);
    let at = |start: u32| text[start as usize..].split_whitespace().next().unwrap_or_default().to_string();
    match lower::compile_with(&mut u, &source, Config::from_options(&[]), None) {
        Ok(_) => Some(Vec::new()),
        Err(r) => Some(r.diags.items.iter().map(|d| (at(d.start), d.message.clone())).collect()),
    }
}

/// Each use is an error that names the member, its class and the class using it (#1287).
#[test]
fn protected_members_of_a_self_type_are_errors() {
    let text = "package a { class Fact { protected def factory: String = \"f\"; protected var v = 1 } }
package b {
  trait Snip { this: a.Fact =>
    def f = factory
    class I { def g = Snip.this.factory }
    def h = v
  }
}";
    let Some(errors) = errors(text) else { return };
    let error = |at: &str, member: &str, class: &str| {
        (at.to_string(), format!("illegal access to protected {member} in class Fact from {class}"))
    };
    let mut expected = [
        error("factory", "method factory", "trait Snip"),
        error("Snip.this.factory", "method factory", "class I"),
        error("v", "variable v", "trait Snip"),
    ];
    let mut errors = errors;
    errors.sort();
    expected.sort();
    assert_eq!(errors, expected);
}
