//! Atomic field updaters of a named field: `newUpdater` becomes a factory call of Scala Native's
//! `AtomicFieldUpdater` bound to the field (nscplugin's `rewriteAtomicFieldUpdater`).

mod snippet;

use snippet::jars;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

/// A class with volatile variables and a private one, and the updaters' imports.
const CELL: &str = "import java.util.concurrent.atomic.*\n\
class Cell { @volatile var n: Int = 0; @volatile var l: Long = 0L; @volatile var s: String = \"\"; \
var plain: Int = 0; @volatile private var hidden: Int = 0 }\n";

/// Lowers `uses` beside `CELL`: the NIR of `class`, else the refusal or errors; `None` without
/// the library jars.
fn lowered(uses: &str, class: &str) -> Option<Result<String, String>> {
    let jars = jars()?;
    let mut u = Universe::open(&jars).unwrap();
    let source = SourceFile::new("cell.scala", format!("{CELL}{uses}"));
    let files = match lower::compile_with(&mut u, &source, Config::from_options(&[]), None) {
        Ok((_, diags)) if diags.has_errors() => {
            return Some(Err(diags.items.iter().map(|d| d.message.clone()).collect::<Vec<_>>().join("\n")));
        }
        Ok((files, _)) => files,
        Err(r) => return Some(Err(r.what)),
    };
    let file = files.iter().find(|f| f.name == class).unwrap_or_else(|| panic!("{class} missing"));
    let (mut caches, mut pool) = (nir::Caches::default(), nir::Pool::default());
    let defs = nir::Reader::new(&file.bytes, &mut caches, &mut pool).unwrap().all().unwrap();
    Some(Ok(defs.iter().map(|d| nir::show::defn(&pool, d, true)).collect::<Vec<_>>().join("\n")))
}

#[test]
fn updaters_call_the_factory_of_their_kind_with_a_binding_of_the_field() {
    let uses = "object Uses {\n  \
                val I = AtomicIntegerFieldUpdater.newUpdater(classOf[Cell], \"n\")\n  \
                val L = AtomicLongFieldUpdater.newUpdater(classOf[Cell], \"l\")\n  \
                val S = AtomicReferenceFieldUpdater.newUpdater(classOf[Cell], classOf[String], \"s\")\n}\n";
    let Some(nir) = lowered(uses, "Uses$") else { return };
    let nir = nir.unwrap_or_else(|e| panic!("{e}"));
    for kind in ["Integer", "Long", "Reference"] {
        let call = format!("@scala.scalanative.runtime.AtomicFieldUpdater::static create{kind}FieldUpdater(");
        assert!(nir.contains(&call), "no {kind} factory in\n{nir}");
    }
    for field in ["n", "l", "s"] {
        assert!(nir.contains(&format!("@Cell::{field}\n")), "no binding of {field} in\n{nir}");
    }
}

#[test]
fn updaters_of_a_class_given_by_get_class_are_refused() {
    let uses = "object Uses { def u(c: Cell) = AtomicIntegerFieldUpdater.newUpdater(c.getClass, \"n\") }\n";
    let Some(result) = lowered(uses, "Uses$") else { return };
    let refusal = result.expect_err("a refusal");
    assert!(refusal.contains("atomic field updaters of a class given by `getClass`"), "{refusal}");
}

#[test]
fn updaters_nscplugin_cannot_prove_are_errors_with_its_messages() {
    let cases = [
        (
            "def u(n: String) = AtomicIntegerFieldUpdater.newUpdater(classOf[Cell], n)",
            "Atomic field updater field name must be a literal string",
        ),
        (
            "def u(c: Class[Cell]) = AtomicIntegerFieldUpdater.newUpdater(c, \"n\")",
            "Atomic field updater class must be a literal classOf[T] expression or getClass on a statically typed value",
        ),
        (
            "def u = AtomicIntegerFieldUpdater.newUpdater(classOf[Cell], \"m\")",
            "class Cell does not contain field m",
        ),
        (
            "def u = AtomicIntegerFieldUpdater.newUpdater(classOf[Cell], \"plain\")",
            "Atomic field updater requires a volatile mutable field plain",
        ),
        (
            "def u = AtomicLongFieldUpdater.newUpdater(classOf[Cell], \"n\")",
            "Atomic field updater type does not match field n",
        ),
        (
            "def u = AtomicIntegerFieldUpdater.newUpdater(classOf[Cell], \"hidden\")",
            "Atomic field updater cannot access field hidden: it is private to class Cell but used from object Uses",
        ),
    ];
    for (def, message) in cases {
        let uses = format!("object Uses {{\n  {def}\n}}\n");
        let Some(result) = lowered(&uses, "Uses$") else { return };
        let error = result.expect_err("an error");
        assert!(error.contains(message), "{message}: {error}");
    }
}
