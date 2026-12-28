//! Macro calls of the library `tests/macros/lib` expanded in the REPL and in a script, their
//! implementations run in the VM.

mod run_limit;

use run_limit::RUN_TIMEOUT_SECS;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const INPUT: &str = "import macrolib.Macros.*
twice(21)
greet(\"Bob\")
pair(\"a\")
listOf(1, 2)
incremented(41)
plusOneTwice(2)
wrapped(1L)
logged(\"x\")
answer
fail
describe(3)
describe(\"x\")
describe(1.5)
elemOf(List(1, 2))
plusOne(41)
case class D(x: Int = 7)
firstDefault[D]
tupled(1, \"a\")
type DA = D
firstDefault[DA]
type LI = List[Int]
typeArgCount[LI]
typeArgCount[List[Int]]
object K { final val three = 3 }
plusOne(K.three)
macrolib.Tuples.elemKind[List[Nothing]]
macrolib.Tuples.elemKind[List[String]]
";

const REPL_OUTPUT: &str = "val res0: Int = 42
val res1: String = \"Hello, Bob!\"
val res2: (String, String) = (\"a\", \"a\")
val res3: List[Int] = List(1, 2)
val res4: Int = 42
val res5: Int = 6
val res6: List[Long] = List(1L)
x
val res7: String = \"x\"
val res8: Int = 42
-- Error: ----------------------------------------------------------------------
1 |fail
  |^^^^
  |Failed to evaluate macro.
  |  Caused by class java.lang.RuntimeException: the macro failed
1 error found
val res10: String = \"an Int: 3\"
val res11: String = \"a String: x\"
val res12: String = \"something else\"
val res13: String = \"Some(1)\"
val res14: Int = 42
// defined case class D
val res15: Option[Any] = Some(7)
val res16: Tuple = (1, \"a\")
// defined alias type DA = D
val res17: Option[Any] = None
// defined alias type LI = List[Int]
val res18: Int = 0
val res19: Int = 1
// defined object K
-- unsupported: Literal.constant of a term other than a literal
val res21: String = \"Int or Nothing\"
val res22: String = \"other\"
";

const SCRIPT: &str = "import macrolib.Macros.*
import macrolib.Tuples.*
inline def thrice(inline x: Int): Int = ${ twiceImpl('{ x + x / 2 }) }
type Fst[X] = X match { case (a, b) => a }
type LI = List[Int]
def fstShown[A]: String = macrolib.TypeShapes.dealiasedAndSimplified[Fst[A]]
@scala.annotation.experimental class Outer(val tag: String):
  class Inner { def who: String = \"inner of \" + tag }
  def make(): macrolib.Svc = macrolib.Extending.make[Inner]()
@main @scala.annotation.experimental def run(): Unit =
  println(thrice(4))
  println(size[(Int, String) & Tuple])
  println(labels[(\"id\", \"name\") & Tuple])
  println(sizeOf[(Int, String)])
  println(logged(3))
  println(twice(21))
  println(greet(\"Bob\"))
  println(pair(1.5))
  println(listOf('a', 'b'))
  println(incremented(1))
  val n = 4
  println(plusOneTwice(n))
  println(wrapped(\"w\"))
  println(shownInQuote)
  println(loneSurrogates)
  println(fstShown[Int])
  println(macrolib.Rpc.make().run())
  val o = Outer(\"o\")
  println(o.make().asInstanceOf[o.Inner].who)
  println(macrolib.Extending.make[macrolib.Cell[Int]]().asInstanceOf[macrolib.Cell[Int]].size)
  println(macrolib.TypeShapes.dealiasSteps[Int])
  println(macrolib.TypeShapes.dealiasSteps[LI])
  println(macrolib.TypeIdentity.probe[Int])
  println(macrolib.TermRefs.ofType[macrolib.Cell[Int]])
";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scivolo(args: &[&str], input: &str, env: &[(&str, &str)]) -> Output {
    let jar = root().join("tests/macros/lib/macros.jar");
    let mut child = Command::new(env!("CARGO_BIN_EXE_scivolo"))
        .env("SCIVOLO_TIMEOUT", RUN_TIMEOUT_SECS)
        .envs(env.iter().copied())
        .arg("--cp")
        .arg(jar)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn libs_missing() -> bool {
    let missing = libs::jars().is_err() && std::env::var_os("CI").is_none();
    if missing {
        eprintln!("skipped: Scala Native libraries are not in the Coursier cache");
    }
    missing
}

#[test]
fn macros_expand_in_the_repl() {
    if libs_missing() {
        return;
    }
    let out = scivolo(&[], INPUT, &[]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout, REPL_OUTPUT, "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn macros_expand_in_a_script() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("macros", SCRIPT);
    let expected = "12\n2\nList(id, name)\n2\n3\n3\n42\nHello, Bob!\n(1.5,1.5)\nList(a, b)\n2\n10\nList(w)\nscala.collection.immutable.List[T]1\n\
        \"a<d800>\\n\" \u{1b}[32m'<dc00>'\u{1b}[0m Literal(StringConstant(\"a<d800>\n\")) \
        Literal(CharConstant('<dc00>')) ConstantType(CharConstant('<dc00>'))\n\
        run$package.Fst[A]; run$package.Fst[A]\n42\ninner of o\n3\n0 true\n1 true\ntrue true true true false\n\
        macrolib Cell true TermRef macrolib Cell macrolib.Cell \
        TermRef(ThisType(TypeRef(NoPrefix(), \"macrolib\")), \"Cell\") \
        TermRef(ThisType(TypeRef(NoPrefix,module class macrolib)),class Cell) true true true\n";
    assert_eq!(stdout, expected, "{stderr}");
}

/// Runs `script` as a script in directory `name` of the test directory; its stdout and stderr.
fn run_script(name: &str, script: &str) -> (String, String) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("run.scala");
    std::fs::write(&file, script).unwrap();
    let cache = dir.join("cache");
    let _ = std::fs::remove_dir_all(cache.join("scripts"));
    let env = [("SCIVOLO_CACHE", cache.to_str().unwrap())];
    let out = scivolo(&[file.to_str().unwrap()], "", &env);
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// A quote defining values spliced both into a tree `changeOwner` moves into a method and beside
/// it keeps its owner beside it (#861), and so does the tree `changeOwner` is called on (#902); a
/// tree walk of a quote finds the definitions of the quotes filling its holes (#919), the macros
/// run from the NIR of macros.jar: the program prints what dotty's does.
#[test]
fn quotes_with_filled_holes_own_their_fillings() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("shared_fills", include_str!("../../../tests/macros/OwnedFills.scala"));
    let expected = "(63,42,84)\n42\n36\n14\n8\n126\n\
                    g of f, p of g, q of g; g of macro, p of g, q of g; false; g of f, p of g, q of g\n\
                    68\na of macro\nb of macro, c of b, d of macro, c of d\n\
                    e of macro, m of e, p of m, q of m, c of q\nb of macro, i of b\n\
                    $anonfun of macro, p of $anonfun, z of $anonfun\nc of macro\nc of b\n";
    assert_eq!(stdout, expected, "{stderr}");
}

const LAMBDA_IN_MACRO_ARGUMENT: &str = "import macrolib.Macros.*
def byName[A](x: => A): A = x
def one(f: Int => Int): Int = f(1)
@main def run(): Unit = println(byName(one(n => twice(List(1, 2).map(x => x + n).sum))))
";

/// A lambda in the argument of a macro belongs to the definition around the macro's call, not to
/// that around the by-name argument the call is in, so it captures `n` (#1390).
#[test]
fn lambdas_in_macro_arguments_belong_to_the_definition_around_the_call() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("lambda_in_macro_argument", LAMBDA_IN_MACRO_ARGUMENT);
    assert_eq!(stdout, "10\n", "{stderr}");
}

const PARAM_ANNOTATIONS: &str = "import macrolib.Searches.*
class V[T](val x: T)
class poly[T](val v: V[T]) extends scala.annotation.StaticAnnotation
case class P(@poly(V(\"a\"): V[String]) name: String, @poly(V(1)) n: Int)
@main @scala.annotation.experimental def run(): Unit =
  println(fieldAnnotationsOf[P])
  println(paramAnnotationValues[P].collect { case p: poly[?] => p.v.x })
";

#[test]
fn macros_see_the_typed_annotations_of_class_parameters_only_on_parameters() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("param_annotations", PARAM_ANNOTATIONS);
    let expected = "name: poly[java.lang.String], n: poly[scala.Int], name: , n: \nList(a, 1)\n";
    assert_eq!(stdout, expected, "{stderr}");
}

const FAILING_CANDIDATES: &str = "import macrolib.UnionCodec
import scala.compiletime.summonFrom
inline def found[C]: String = summonFrom {
  case _: C => \"found\"
  case _    => \"none\"
}
@main def run(): Unit =
  println(found[UnionCodec[Int | String]])
  println(found[UnionCodec[Int]])
  println(UnionCodec.found[Int | String])
  println(UnionCodec.found[Int])
";

const ILL_TYPED_CANDIDATES: &str = "import macrolib.Boxed
import scala.compiletime.summonFrom
inline def found[C]: String = summonFrom {
  case _: C => \"found\"
  case _    => \"none\"
}
@main def run(): Unit =
  println(found[Boxed[Int]])
  println(Boxed.found[Int])
";

#[test]
fn an_implicit_whose_macro_builds_an_ill_typed_tree_is_a_failing_candidate() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("ill_typed_candidates", ILL_TYPED_CANDIDATES);
    assert_eq!(stdout, "none\nfalse\n", "{stderr}");
}

#[test]
fn an_implicit_whose_macro_aborts_after_the_typer_is_a_failing_candidate() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("failing_candidates", FAILING_CANDIDATES);
    assert_eq!(stdout, "found\nnone\ntrue\nfalse\n", "{stderr}");
}

const REQUIRED_MODULES: &str = "package probe
import macrolib.Modules
object Holder:
  object Inner:
    val a = 1
trait HasObj:
  object FromTrait
object Heir extends HasObj
@main def run(): Unit =
  println(Modules.required(\"probe.Holder.Inner\"))
  println(Modules.required(\"scala.collection.immutable.List\"))
  println(Modules.required(\"probe.Heir.FromTrait\"))
";

#[test]
fn required_module_finds_an_object_in_an_object() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("required_modules", REQUIRED_MODULES);
    assert_eq!(
        stdout, "probe.Holder$.Inner\nscala.collection.immutable.List\nprobe.HasObj.FromTrait\n",
        "{stderr}"
    );
}

const REPEATED_ARGUMENTS: &str = "import macrolib.Macros.*
import scala.collection.immutable
def size(xs: Seq[Int]): Int = xs.size
def sum(xs: immutable.Iterable[Int]): Int = xs.sum
inline def sizes(inline xs: Int*): Int = ${ twiceImpl('{ size(xs) }) }
inline def sums(xs: Int*): Int = ${ twiceImpl('{ sum(xs) }) }
def passedOn(xs: Int*): Int = sizes(xs*)
@main def run(): Unit =
  println((sizes(1, 2), sizes(), sizes(1), sizes(List(1, 2)*), passedOn(1, 2, 3)))
  println((sums(1, 2), sums(), sums(List(1, 2)*)))
";

#[test]
fn a_repeated_argument_of_a_macro_is_a_seq() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("repeated_arguments", REPEATED_ARGUMENTS);
    assert_eq!(stdout, "(4,0,2,4,6)\n(6,0,6)\n", "{stderr}");
}

const SUB_ANNOTATIONS: &str = "import macrolib.{SubAnnotations, baseMark, subMark}
case class C(@subMark(\"s\") @baseMark(\"b\") a: Int, @baseMark(\"b2\") @subMark(\"s2\") b: Int, @subMark c: Int, d: Int)
@main def run(): Unit =
  println(SubAnnotations.marked[C])
";

const SPLICED_MEMBERS: &str = "import macrolib.SplicedMembers.*
@main def run(): Unit =
  println(param(2))
  println(cell((1, \"x\")))
";

const SPLICED_CLASHES: &str = "import macrolib.SplicedMembers.*
@main def run(): Unit =
  println(overload((1, \"x\")))
  println(shaped((1, \"x\")))
";

/// Quotes' local classes with members of the spliced type `V`, from macros.jar: those used as
/// `V` and as the spliced type print what dotty 3.10.1 prints; two methods that clash once `V`
/// is spliced are refused with E120 at the calls, as 3.10.1 refuses them (#1076, #1318).
#[test]
fn quoted_local_classes_take_their_spliced_member_types_as_in_dotty_3_10() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("spliced_members", SPLICED_MEMBERS);
    assert_eq!(stdout, "List(2, 2)\n(1,x)\n", "{stderr}");

    let (stdout, stderr) = run_script("spliced_clashes", SPLICED_CLASHES);
    assert_eq!(stdout, "", "{stderr}");
    let clash = "|Conflicting definitions:\n  |def f(a: (Int, String)): String in class Box and\n";
    for call in ["3 |  println(overload((1, \"x\")))\n", "4 |  println(shaped((1, \"x\")))\n"] {
        let at = stderr.find(call).unwrap_or_else(|| panic!("{stderr}"));
        let header = stderr[..at].lines().last().unwrap_or_default();
        assert!(header.starts_with("-- [E120] Naming Error: "), "{stderr}");
        assert!(stderr[at..].contains(clash), "{stderr}");
    }
}

#[test]
fn get_annotation_finds_an_annotation_of_a_subclass() {
    if libs_missing() {
        return;
    }
    let (stdout, stderr) = run_script("sub_annotations", SUB_ANNOTATIONS);
    assert_eq!(stdout, "List(a=b, b=s2, c=-)\n", "{stderr}");
}
