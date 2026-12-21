//! The `VarHandle`s of fields in javalib's build: lookups become handles of a field binding,
//! accesses typed calls of `NativeVarHandle` (nscplugin's `VarHandleInterop`).

mod snippet;

use snippet::jars;
use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

/// A class with a `Long`, an `Int` and a `String` variable and their handles, in javalib's package.
const CELL: &str = "package java.lang\nimport java.lang.invoke.{MethodHandles, VarHandle}\n\
class Cell { @volatile var n: scala.Long = 0L; @volatile var i: scala.Int = 0; @volatile var s: String = \"\"; val k = 1 }\n\
object Cell {\n  \
  val N: VarHandle = MethodHandles.privateLookupIn(classOf[Cell], MethodHandles.lookup())\n    \
    .findVarHandle(classOf[Cell], \"n\", classOf[scala.Long])\n  \
  val I: VarHandle = MethodHandles.privateLookupIn(classOf[Cell], MethodHandles.lookup())\n    \
    .findVarHandle(classOf[Cell], \"i\", classOf[scala.Int])\n  \
  val S: VarHandle = MethodHandles.privateLookupIn(classOf[Cell], MethodHandles.lookup())\n    \
    .findVarHandle(classOf[Cell], \"s\", classOf[String])\n}\n";

/// Lowers `uses`, an object `Uses` beside `CELL`, in javalib's build: the NIR of `class`, else the
/// refusal or errors; `None` without the library jars.
fn lowered(uses: &str, class: &str) -> Option<Result<String, String>> {
    lowered_source(&format!("{CELL}{uses}"), class)
}

/// Lowers `source` in javalib's build: the NIR of `class`, else the refusal or errors; `None`
/// without the library jars.
fn lowered_source(source: &str, class: &str) -> Option<Result<String, String>> {
    let mut jars = jars()?;
    let jdk = jars.len()..jars.len() + 1;
    jars.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/jdk-stubs.jar"));
    let mut u = Universe::open(&jars).unwrap();
    u.set_jdk_jars(jdk);
    u.set_javalib_sources();
    let source = SourceFile::new("cell.scala", source.to_owned());
    let files = match lower::compile_with(&mut u, &source, Config::from_options(&[]), None) {
        Ok((files, _)) => files,
        Err(r) if r.diags.has_errors() => {
            return Some(Err(r.diags.items.iter().map(|d| d.message.clone()).collect::<Vec<_>>().join("\n")));
        }
        Err(r) => return Some(Err(r.what)),
    };
    let file = files.iter().find(|f| f.name == class).unwrap_or_else(|| panic!("{class} missing"));
    let (mut caches, mut pool) = (nir::Caches::default(), nir::Pool::default());
    let defs = nir::Reader::new(&file.bytes, &mut caches, &mut pool).unwrap().all().unwrap();
    Some(Ok(defs.iter().map(|d| nir::show::defn(&pool, d, true)).collect::<Vec<_>>().join("\n")))
}

/// Asserts that the NIR of `Uses` for `uses` calls each of `methods` of `NativeVarHandle`.
fn assert_calls(uses: &str, methods: &[&str]) {
    let Some(nir) = lowered(uses, "java.lang.Uses$") else { return };
    let nir = nir.unwrap_or_else(|e| panic!("{e}"));
    for m in methods {
        assert!(
            nir.contains(&format!("@scala.scalanative.runtime.NativeVarHandle, {m}(")),
            "no {m} in\n{nir}"
        );
    }
}

#[test]
fn lookups_bind_the_field_address_through_the_handle_factory_of_its_kind() {
    let Some(nir) = lowered("", "java.lang.Cell$") else { return };
    let nir = nir.unwrap_or_else(|e| panic!("{e}"));
    for factory in ["createLongHandle", "createIntHandle", "createReferenceHandle"] {
        assert!(nir.contains(&format!("@scala.scalanative.runtime.VarHandle$, {factory}(")), "{nir}");
    }
    assert!(nir.contains("field %") && nir.contains("@java.lang.Cell::n"), "{nir}");
}

#[test]
fn adding_calls_the_typed_access_if_the_variable_type_is_exact_else_the_adapted_one() {
    let uses = "object Uses {\n  def next(c: Cell): scala.Long = Cell.N.getAndAdd(c, 1L).asInstanceOf[scala.Long]\n  \
                def bump(c: Cell): Unit = { Cell.I.getAndAdd(c, 2); () }\n}\n";
    assert_calls(uses, &["validateInvocation", "isExactVariableType", "addLong", "addInt", "invokeAdapted"]);
}

#[test]
fn reads_and_writes_call_the_typed_get_and_set() {
    let uses = "object Uses {\n  def get(c: Cell): scala.Long = Cell.N.getVolatile(c).asInstanceOf[scala.Long]\n  \
                def set(c: Cell): Unit = Cell.N.setRelease(c, 3L)\n  def boxed(c: Cell): Any = Cell.N.get(c)\n}\n";
    assert_calls(uses, &["getLong", "setLong", "getBoxedReference"]);
}

#[test]
fn compares_and_exchanges_call_their_typed_accesses() {
    let uses = "object Uses {\n  def cas(c: Cell): Boolean = Cell.N.compareAndSet(c, 0L, 1L)\n  \
                def weak(c: Cell): Boolean = Cell.I.weakCompareAndSetAcquire(c, 0, 1)\n  \
                def cae(c: Cell): scala.Long = Cell.N.compareAndExchange(c, 1L, 2L).asInstanceOf[scala.Long]\n  \
                def swap(c: Cell): String = Cell.S.getAndSet(c, \"x\").asInstanceOf[String]\n}\n";
    assert_calls(uses, &["compareLong", "weakCompareInt", "compareExchangeLong", "exchangeReference"]);
}

#[test]
fn bitwise_accesses_pass_their_operation() {
    let uses = "object Uses {\n  def or(c: Cell): scala.Int = Cell.I.getAndBitwiseOr(c, 4).asInstanceOf[scala.Int]\n  \
                def xor(c: Cell): Unit = { Cell.I.getAndBitwiseXorRelease(c, 1); () }\n}\n";
    assert_calls(uses, &["bitwiseInt"]);
}

#[test]
fn lookups_nscplugin_cannot_prove_are_errors_with_its_messages() {
    let cases = [
        (
            "def h(n: String) = MethodHandles.lookup().findVarHandle(classOf[Cell], n, classOf[scala.Long])",
            "VarHandle field name must be a literal string",
        ),
        (
            "def h = MethodHandles.lookup().findVarHandle(classOf[Cell], \"n\", classOf[scala.Long])",
            "VarHandle cannot access field n: it is private to class Cell but used from object Uses",
        ),
        (
            "def h = MethodHandles.privateLookupIn(classOf[Cell], MethodHandles.lookup())\n    \
          .findVarHandle(classOf[Cell], \"n\", classOf[scala.Int])",
            "VarHandle type does not match field n",
        ),
        (
            "def h = MethodHandles.privateLookupIn(classOf[Cell], MethodHandles.lookup())\n    \
          .findVarHandle(classOf[Cell], \"k\", classOf[scala.Int])",
            "VarHandle requires a mutable field k",
        ),
        (
            "def h = MethodHandles.privateLookupIn(classOf[Cell], MethodHandles.lookup())\n    \
          .findVarHandle(classOf[Cell], \"m\", classOf[scala.Int])",
            "class Cell does not contain field m",
        ),
    ];
    for (def, message) in cases {
        let uses = format!("import java.lang.invoke.MethodHandles\nobject Uses {{\n  {def}\n}}\n");
        let Some(result) = lowered(&uses, "java.lang.Uses$") else { return };
        let error = result.expect_err("an error");
        assert!(error.contains(message), "{message}: {error}");
    }
}

/// A program sees the JDK's `VarHandle` with its signature polymorphic access methods over
/// javalib's `_VarHandle` (`JdkMemberDeclarations.scala`); its accesses are rewritten as in javalib.
#[test]
fn programs_call_the_typed_accesses_of_field_handles() {
    let Some(jars) = jars() else { return };
    let mut u = Universe::open(&jars).unwrap();
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/programs/fieldvarhandles/fieldvarhandles.scala"),
    )
    .unwrap();
    let files = lower::compile(&mut u, &SourceFile::new("fieldvarhandles.scala", source), &[])
        .unwrap_or_else(|r| panic!("{}", r.what));
    let file = files.iter().find(|f| f.name == "fieldvarhandles$").expect("fieldvarhandles$");
    let (mut caches, mut pool) = (nir::Caches::default(), nir::Pool::default());
    let defs = nir::Reader::new(&file.bytes, &mut caches, &mut pool).unwrap().all().unwrap();
    let nir = defs.iter().map(|d| nir::show::defn(&pool, d, true)).collect::<Vec<_>>().join("\n");
    for m in ["addLong", "compareLong", "exchangeReference"] {
        assert!(
            nir.contains(&format!("@scala.scalanative.runtime.NativeVarHandle, {m}(")),
            "no {m} in\n{nir}"
        );
    }
    assert!(nir.contains("@scala.runtime.BoxesRunTime::static boxToLong(long)"), "{nir}");
}

/// A Java static of the JDK stubs, `@static` there, stays where it is after a call in the source
/// selects it: an access of a `Long` handle whose result is boxed still finds
/// `BoxesRunTime.boxToLong`, as in javalib's VarHandle.scala:417.
#[test]
fn selected_jdk_statics_stay_members_of_their_object() {
    let uses = "object Uses {\n  def box(x: scala.Long): AnyRef = scala.runtime.BoxesRunTime.boxToLong(x)\n  \
                def add(c: Cell): AnyRef = Cell.N.getAndAdd(c, 1L)\n}\n";
    let Some(nir) = lowered(uses, "java.lang.Uses$") else { return };
    let nir = nir.unwrap_or_else(|e| panic!("{e}"));
    assert!(nir.contains("@scala.runtime.BoxesRunTime::static boxToLong(long)"), "{nir}");
    assert!(nir.contains("@scala.scalanative.runtime.NativeVarHandle, addLong("), "{nir}");
}

/// In javalib's build, `VarHandle$AccessMode` is javalib's `_VarHandle.AccessMode`, an `Enum`, not
/// the JDK stub's: its `name()` is called without a cast, as Scala Native's VarHandle.scala:109.
#[test]
fn access_modes_call_enum_methods_without_a_cast() {
    let uses = "object Uses { def n(m: java.lang.invoke._VarHandle.AccessMode): String = m.name() }\n";
    let Some(nir) = lowered(uses, "java.lang.Uses$") else { return };
    let nir = nir.unwrap_or_else(|e| panic!("{e}"));
    assert!(!nir.contains("as[@java.lang.Enum]"), "{nir}");
    assert!(nir.contains("method %1 <m> : @java.lang.invoke.VarHandle$AccessMode, name()"), "{nir}");
}

/// In javalib's build, the class literal of object `_VarHandle.AccessMode` in its `writeReplace`
/// is of its module class `VarHandle$AccessMode$` (Scala Native's VarHandle.scala:38).
#[test]
fn the_access_mode_object_replaces_itself_by_its_module_class() {
    let source = "package java.lang.invoke\nabstract class _VarHandle\nobject _VarHandle {\n  \
                  final class AccessMode private (name: String, ordinal: Int) extends java.lang._Enum[AccessMode](name, ordinal)\n  \
                  object AccessMode { final val GET: AccessMode = new AccessMode(\"GET\", 0) }\n}\n";
    let Some(nir) = lowered_source(source, "java.lang.invoke.VarHandle$AccessMode$") else { return };
    let nir = nir.unwrap_or_else(|e| panic!("{e}"));
    assert!(nir.contains("classOf[@java.lang.invoke.VarHandle$AccessMode$]"), "{nir}");
}
