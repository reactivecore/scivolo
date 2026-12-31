//! Programs of several files compiled in one run, in every order of their files.

use std::path::{Path, PathBuf};
use std::process::Command;

const USES: &str = "object Main {
  val tcp = IO(Tcp)
  def udp = IO(Udp)
  def main(args: Array[String]): Unit = println((tcp, udp))
}
";

const OBJECTS: &str = "object Tcp extends Id[TcpExt] { def name = \"tcp\" }
class TcpExt extends IO.Extension
object Udp extends Base
class Base extends Id[UdpExt] { def name = \"udp\" }
class UdpExt extends TcpExt
";

const LIBRARY: &str = "trait Id[T] { def name: String }
object IO {
  trait Extension
  def apply[T <: Extension](key: Id[T]): String = key.name
}
";

#[test]
fn inferred_types_read_the_bounds_of_objects_in_later_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("tmp/jvm-test/file_order");
    std::fs::create_dir_all(&dir).expect("the test directory");
    let files =
        [("Uses.scala", USES), ("Objects.scala", OBJECTS), ("Library.scala", LIBRARY)].map(|(name, code)| {
            let file = dir.join(name);
            std::fs::write(&file, code).expect("a source file");
            file
        });

    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let files = order.map(|i| files[i].clone());
        let printed = compiled_and_run(&root, &dir.join("out"), &files);
        assert!(printed.is_none_or(|p| p == "(tcp,udp)\n"), "{order:?}");
    }
}

const CONTEXT: &str = "package machine
// Non-ASCII characters and comments, äöüß €, that make the definition of `status` lie past the end
// of the other files, and make its offset in bytes another one than in characters: ääääääääääääää.
final class Context(good: Boolean) {
  private[machine] def status: Status = if (good) Good else Failed
}
";

const STATUS: &str = "package machine
sealed abstract class Status
case object Good extends Status
case object Failed extends Status
";

const CHECKS: &str = "package machine
object Checks { // ääää
  inline def check(inline c: Context): String = if (c.status eq Good) \"é good\" else \"é bad\"
}
";

const MAIN: &str = "object Main {
  def main(args: Array[String]): Unit =
    println(machine.Checks.check(new machine.Context(true)).length)
}
";

#[test]
fn inline_accessors_have_a_position_in_the_file_of_their_class() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("tmp/jvm-test/accessor_order");
    std::fs::create_dir_all(&dir).expect("the test directory");
    let files = [
        ("Context.scala", CONTEXT),
        ("Status.scala", STATUS),
        ("Checks.scala", CHECKS),
        ("Main.scala", MAIN),
    ]
    .map(|(name, code)| {
        let file = dir.join(name);
        std::fs::write(&file, code).expect("a source file");
        file
    });

    for order in [[3, 0, 1, 2], [0, 1, 2, 3], [2, 3, 1, 0], [1, 0, 3, 2]] {
        let files = order.map(|i| files[i].clone());
        let printed = compiled_and_run(&root, &dir.join("out"), &files);
        assert!(printed.is_none_or(|p| p == "6\n"), "{order:?}");
    }
}

const MACROS: &str = "import scala.quoted.*
object Macros {
  inline def name: String = ${ nameImpl }
  def nameImpl(using Quotes): Expr[String] = Expr(\"name\")
}
";

const RUNTIME: &str = "trait Runtime {
  final def run[E, A](f: Fiber[E, A]): Unit =
    Effect.async[E, A] { callback => f.unsafe.addObserver(callback(_)) }
}
object Main { def main(args: Array[String]): Unit = println(Macros.name) }
";

const FIBER: &str = "trait Fiber[E, A] {
  trait Api { def addObserver(f: Exit[E, A] => Unit): Unit }
  def unsafe: Api
}
";

const EFFECT: &str = "sealed trait Effect[+E, +A] { def z = Macros.name }
object Effect { def async[E, A](r: (Effect[E, A] => Unit) => Unit): Unit = () }
sealed trait Exit[+E, +A] extends Effect[E, A] { self => }
";

#[test]
fn an_argument_conforms_by_the_parents_of_a_class_in_a_later_file() {
    let files = [
        ("Macros.scala", MACROS),
        ("Runtime.scala", RUNTIME),
        ("Fiber.scala", FIBER),
        ("Effect.scala", EFFECT),
    ];
    prints_in_orders("parent_order", &files, &[&[0, 1, 2, 3], &[1, 2, 3, 0], &[1, 0, 3, 2]], "name\n");
}

const FLAGS: &str = "object Uses {
  def flags(params: List[untpd.ValDef]) = {
    val a = params.map(p => p.withFlags(1))
    val b: List[untpd.ValDef] = a
    b
  }
}
object Main { def main(args: Array[String]): Unit = println(Uses.flags(List(new Trees.ValDef[Trees.Untyped])).length) }
";

const UNTYPED: &str = "object untpd extends Trees.Instance[Trees.Untyped]
";

const TREES: &str = "object Trees {
  type Untyped = Type | Null
  class Type
  abstract class Tree[+T <: Untyped] { type ThisTree[+T <: Untyped] <: Tree[T] }
  abstract class DefTree[+T <: Untyped] extends Tree[T] {
    type ThisTree[+T <: Untyped] <: DefTree[T]
    def withFlags(n: Int): ThisTree[Untyped] = this.asInstanceOf[ThisTree[Untyped]]
  }
  class ValDef[+T <: Untyped] extends DefTree[T] { type ThisTree[+T <: Untyped] = ValDef[T] }
  abstract class Instance[T <: Untyped] { type ValDef = Trees.ValDef[T] }
}
";

#[test]
fn an_inferred_result_reads_the_type_member_of_a_class_in_a_later_file() {
    let files = [("Flags.scala", FLAGS), ("Untyped.scala", UNTYPED), ("Trees.scala", TREES)];
    prints_in_orders("member_order", &files, THREE_FILES, "1\n");
}

const NAMES: &str = "object Uses {
  def names(refs: List[Ref]) = refs.flatMap {
    case r: TypeRef => Some(r.paramName -> 1)
    case _ => None
  }
  val first = names(List(new TypeRef)).find((n: TypeName, _: Int) => n.isType)
}
object Main { def main(args: Array[String]): Unit = println(Uses.first.isDefined) }
";

const TYPES: &str = "abstract class Name
class TypeName extends Name { def isType = true }
abstract class Lambda { type ThisName <: Name; def name: ThisName }
class TypeLambda extends Lambda { type ThisName = TypeName; def name = new TypeName }
abstract class Ref { type L <: Lambda; val binder: L; def paramName: binder.ThisName = binder.name }
class TypeRef extends Ref { type L = TypeLambda; val binder = new TypeLambda }
";

#[test]
fn an_inferred_result_reads_the_overriding_value_of_a_class_in_a_later_file() {
    let files = [("Names.scala", NAMES), ("Types.scala", TYPES)];
    prints_in_orders("value_order", &files, &[&[0, 1], &[1, 0]], "true\n");
}

const SIZES: &str = "object Uses {
  def size(ref: Ref) = ref match {
    case r: TypeRef => r.paramName.size + 1
    case _ => 0
  }
}
object Main { def main(args: Array[String]): Unit = println(Uses.size(new TypeRef(new TypeLambda))) }
";

const LAMBDAS: &str = "abstract class Name { def size: Any }
class TypeName extends Name { def size: Int = 1 }
abstract class Lambda { type ThisName <: Name; def name: ThisName }
class TypeLambda extends Lambda { type ThisName = TypeName; def name = new TypeName }
abstract class Ref { type L <: Lambda; val binder: L; def paramName: binder.ThisName = binder.name }
class TypeRef(val binder: TypeLambda) extends Ref { type L = TypeLambda }
";

#[test]
fn a_selection_finds_the_member_of_the_type_a_class_in_a_later_file_gives() {
    let files = [("Sizes.scala", SIZES), ("Lambdas.scala", LAMBDAS)];
    prints_in_orders("selection_order", &files, &[&[0, 1], &[1, 0]], "2\n");
}

const OVERLOADS: &str = "object Uses {
  def over(n: Any) = \"any\"
  def over(n: TypeName) = \"type name\"
  def kinds(refs: List[TypeRef]) = refs.map(r => r.paramName).map(n => over(n))
  def kind(r: TypeRef) = over(r.paramName)
  def size(r: TypeRef) = { val n = r.paramName; n.size.toString }
}
object Main {
  def main(args: Array[String]): Unit = {
    val r = new TypeRef(new TypeLambda)
    println((Uses.kinds(List(r)), Uses.kind(r), Uses.size(r)))
  }
}
";

#[test]
fn an_overload_is_chosen_by_the_type_a_class_in_a_later_file_gives() {
    let files = [("Overloads.scala", OVERLOADS), ("Lambdas.scala", LAMBDAS)];
    let expected = "(List(type name),type name,1)\n";
    prints_in_orders("overload_order", &files, &[&[0, 1], &[1, 0]], expected);
}

const PATTERN: &str = "import ast.*, tpd.*

object Uses {
  def refined(t: Tree) = t match {
    case RefinedTypeTree(tpt, refinements) => refinements.length
    case _ => 0
  }
}
object Main {
  def main(args: Array[String]): Unit =
    println(Uses.refined(new Trees.RefinedTypeTree[Trees.Type](null, List(null))))
}
";

const TYPED: &str = "package ast

trait Info
object tpd extends Trees.Instance[Trees.Type] with Info {
  def RefinedTypeTree(parent: Tree, refinements: List[Tree], cls: ClassSymbol)(using Context): Tree = parent
}
";

const INSTANCE: &str = "package ast

class Context
class ClassSymbol
object Trees {
  class Type
  type Untyped = Type | Null
  abstract class Tree[+T <: Untyped]
  case class RefinedTypeTree[+T <: Untyped](tpt: Tree[T], refinements: List[Tree[T]]) extends Tree[T]
  abstract class Instance[T <: Untyped] {
    type Tree = Trees.Tree[T]
    type RefinedTypeTree = Trees.RefinedTypeTree[T]
  }
}
";

#[test]
fn an_extractor_named_as_a_method_in_a_later_file_is_the_companion_of_the_type() {
    let files = [("Pattern.scala", PATTERN), ("Typed.scala", TYPED), ("Instance.scala", INSTANCE)];
    prints_in_orders("extractor_order", &files, THREE_FILES, "1\n");
}

const ERASING: &str = "import language.experimental.erasedDefinitions
object Main {
  def apply(f: (Aliases.Token, Int) => Int) = f(new Aliases.Token, 5)
  def main(args: Array[String]): Unit = println(apply((x, y) => y + 1))
}
";

const TOKEN: &str = "import language.experimental.erasedDefinitions
object Aliases { type Token = Capability }
class Capability extends Marker
trait Marker extends compiletime.Erased
";

#[test]
fn a_function_type_has_an_erased_parameter_by_a_class_in_a_later_file() {
    let files = [("Erasing.scala", ERASING), ("Token.scala", TOKEN)];
    prints_in_orders("erased_order", &files, &[&[0, 1], &[1, 0]], "6\n");
}

const REDUCED: &str = "object Main {
  val text: Matches.Of[Names.S] = \"text\"
  def number(x: Matches.Of[Names.I]): Int = x
  def main(args: Array[String]): Unit = println((text, number(1)))
}
";

const MATCHES: &str = "object Matches {
  type Of[X] = X match { case Names.I => Int; case Names.S => String; case List[t] => t }
}
";

const CASES: &str = "object Names { type I = Int; type S = String }
";

#[test]
fn a_match_type_case_is_the_alias_of_a_later_file_and_binds_no_variable() {
    let files = [("Reduced.scala", REDUCED), ("Matches.scala", MATCHES), ("Cases.scala", CASES)];
    prints_in_orders("match_order", &files, THREE_FILES, "(text,1)\n");
}

const DEFAULTS: &str = "trait Defaults {
  val size = 1


  val name = \"defaults\"
}
";

const FENCED: &str = "object Main extends Defaults {
  def main(args: Array[String]): Unit =
    println(name + size)
}
";

#[test]
fn the_release_fence_has_a_line_in_the_file_of_its_class() {
    let files = [("Defaults.scala", DEFAULTS), ("Fenced.scala", FENCED)];
    writes_the_same_in_both_orders("fence_order", files, "defaults1\n", "Main$.class");
}

const CREATING: &str = "object Main {
  def main(args: Array[String]): Unit = println(new Box(1).content)
}
";

const CREATED: &str = "class Box[T](val content: T)
";

#[test]
fn the_class_of_a_new_is_eta_expanded_in_tasty_before_the_file_of_the_class() {
    let files = [("Creating.scala", CREATING), ("Created.scala", CREATED)];
    writes_the_same_in_both_orders("new_order", files, "1\n", "Main.tasty");
}

/// A field of a `Selectable` and a given imported by its type, both named by aliases.
const FIELD_USER: &str = r#"
import Givens.{given Aliases.Text}
object Main {
  def main(args: Array[String]): Unit = println(summon[String] + (Row(Map("n" -> 3)).n + 1))
}
"#;

/// The `Selectable` whose fields an alias names, and the given.
const FIELD_ROW: &str = r#"
class Rows(values: Map[String, Any]) extends Selectable { def selectDynamic(name: String): Any = values(name) }
class Row(values: Map[String, Any]) extends Rows(values) { type Fields = Aliases.Fields }
object Givens { given text: String = "fields" }
"#;

/// The aliases.
const FIELD_ALIASES: &str = r#"
object Aliases { type Text = String; type Fields = (n: Int, s: String) }
"#;

/// Compiles the files in each order: the alias of a `Selectable`'s fields and that of a `given`
/// selector are read in every order, and dotty's output is printed.
#[test]
fn fields_and_given_selectors_are_aliases_of_a_later_file() {
    let files = [("User.scala", FIELD_USER), ("Row.scala", FIELD_ROW), ("Aliases.scala", FIELD_ALIASES)];
    prints_in_orders("fields_order", &files, THREE_FILES, "fields4\n");
}

/// Each order of three files.
const THREE_FILES: &[&[usize]] = &[&[0, 1, 2], &[0, 2, 1], &[1, 0, 2], &[1, 2, 0], &[2, 0, 1], &[2, 1, 0]];

/// Checks that `files`, each a name and its code, compiled in each of `orders` print `expected`.
fn prints_in_orders(test: &str, files: &[(&str, &str)], orders: &[&[usize]], expected: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("tmp/jvm-test").join(test);
    std::fs::create_dir_all(&dir).expect("the test directory");
    for (name, code) in files {
        std::fs::write(dir.join(name), code).expect("a source file");
    }

    for order in orders {
        let files: Vec<PathBuf> = order.iter().map(|&i| dir.join(files[i].0)).collect();
        let printed = compiled_and_run(&root, &dir.join("out"), &files);
        assert!(printed.is_none_or(|p| p == expected), "{order:?}");
    }
}

/// Checks that `files`, each a name and its code, compiled in both orders print `expected` and
/// that the file `output` they are compiled to is the same.
fn writes_the_same_in_both_orders(test: &str, files: [(&str, &str); 2], expected: &str, output: &str) {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test").join(test).join("out");
    let [first, second] = [[0, 1], [1, 0]].map(|order| {
        prints_in_orders(test, &files, &[&order], expected);
        std::fs::read(out.join(output)).expect("an output file")
    });
    assert!(first == second, "{output} differs");
}

/// Compiles `files` in their order into `out` and runs `Main`; what it prints, `None` without java.
fn compiled_and_run(root: &Path, out: &Path, files: &[PathBuf]) -> Option<String> {
    let _ = std::fs::remove_dir_all(out);
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm")).arg("-d").arg(out).args(files).output();
    let run = run.expect("running scivolo-jvm");
    assert!(run.status.success(), "{files:?}: {}", String::from_utf8_lossy(&run.stderr));

    let classpath = format!("{}:{}", out.display(), root.join("ref/libs/scala-library-3.9.0.jar").display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Main"]).output().ok()?;
    assert!(run.status.success(), "{files:?}: {}", String::from_utf8_lossy(&run.stderr));
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

const EXPORTED: &str = "package exported
class Service { type T = Int; type L[A] = List[A]; def go: Int = 1; def all: L[T] = List(2) }
class Wrapper { private val service: Service = Service(); export service.* }
";

const EXPORTING: &str = "package exported
object Inner { class Sub extends Wrapper }
";

const EXPORT_USES: &str = "object Main {
  def main(args: Array[String]): Unit = { val s = new exported.Inner.Sub; println(s.go + s.all.head) }
}
";

#[test]
fn an_export_through_a_private_value_forwards_the_types_of_a_class_in_a_later_file() {
    let files = [("Exporting.scala", EXPORTING), ("Uses.scala", EXPORT_USES), ("Exported.scala", EXPORTED)];
    prints_in_orders("export_order", &files, THREE_FILES, "3\n");
}

const ROOT_NAMES: &str = "def java(x: Int) = x + 1
val scala = \"text\"
object org { val x = 3 }
class javax(val i: Int)
case class com(a: Int)
class Inner { def java(x: Int) = 7; def f = java(2) }
";

const IN_PACKAGE: &str = "package org.lib
import java.util.ArrayList
object Library { def size = new ArrayList[Int]().size + java.lang.Integer.valueOf(3) }
";

const ROOT_USES: &str = "object Main {
  def main(args: Array[String]): Unit = {
    println((java(1), scala + scala.length, org.x, new javax(3).i + javax(4).i, com(1), new Inner().f))
    println((_root_.java.lang.Integer.valueOf(java(1)), _root_.org.lib.Library.size))
  }
}
";

/// The definitions of the empty package precede the root packages, but not for a named package.
#[test]
fn definitions_named_like_root_packages() {
    let files = [("Names.scala", ROOT_NAMES), ("Library.scala", IN_PACKAGE), ("Uses.scala", ROOT_USES)];
    let printed = "(2,text4,3,7,com(1),7)\n(2,3)\n";
    prints_in_orders("root_names", &files, &[&[0, 1, 2], &[2, 1, 0], &[1, 0, 2], &[2, 0, 1]], printed);
}
