//! The `ordinal` of a local sum companion refers to the children after it, which a value
//! definition between them makes an error, unless the companion defines its own (#796).

use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

/// The error messages of compiling `text` alone, none without the library jars.
fn errors(text: &str) -> Option<Vec<String>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    let mut u = Universe::open(&jars).unwrap();
    let source = SourceFile::new("case.scala", text);
    match lower::compile_with(&mut u, &source, Config::from_options(&[]), None) {
        Ok(_) => Some(Vec::new()),
        Err(r) => Some(r.diags.items.iter().map(|d| d.message.clone()).collect()),
    }
}

/// A block with a sealed trait, its companion `companion` and a summoned mirror's `ordinal`.
fn block(companion: &str) -> String {
    format!(
        "object Test {{
  def f = {{
    sealed trait K
    {companion}
    case class K1() extends K
    val z = 1
    case class K2() extends K
    summon[scala.deriving.Mirror.SumOf[K]].ordinal(K2())
  }}
}}"
    )
}

#[test]
fn synthesized_ordinal_of_a_local_companion_is_a_forward_reference() {
    let Some(errors) = errors(&block("object K")) else { return };
    let expected = "forward reference to K2 (defined on line 7) extends over the definition of z (on line 6)";
    assert_eq!(errors, [expected]);
}

#[test]
fn own_ordinal_of_a_local_companion_is_kept() {
    let Some(errors) = errors(&block("object K { def ordinal(x: K): Int = 7 }")) else { return };
    assert_eq!(errors, Vec::<String>::new());
}
