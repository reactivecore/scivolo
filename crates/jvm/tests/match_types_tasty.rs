//! Match types read from TASTy, reduced in user code.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The library: match type aliases in a trait, its object compiled to TASTy.
const LIB: &str = "import scala.compiletime.ops.int.*
final class Label(val getLabel: String)
trait Polyfill {
  type Represented[R] = R match { case IndexedSeq[a] => a }
  type TupleSized[R, A, N <: Int] <: Tuple = N match {
    case 0 => EmptyTuple
    case S[n] => A *: TupleSized[R, A, n]
  }
  type Sized[Repr, L <: Int] = TupleSized[Repr, Represented[Repr], L]
  object Sized { def apply[A](a1: A): Sized[IndexedSeq[A], 1] = Tuple1(a1) }
}
object poly extends Polyfill
type L1[X] = List[X]
type L2[X] = L1[X]
type Elem[X] = X match { case L2[a] => a; case _ => String }
";

/// Uses dotty compiles: `i14921` of dotty's `tests/pos`, and a match type whose pattern applies
/// an alias of an alias of `List`.
const USE: &str = "import poly.*
def failing: Tuple1[Label] = Sized(new Label(\"foo\"))
def elem: Elem[List[Int]] = 1
";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn compile(dest: &Path, classpath: Option<&Path>, source: &Path) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.current_dir(root());
    if let Some(classpath) = classpath {
        run.arg("--cp").arg(classpath);
    }
    run.arg("-d").arg(dest).arg(source).output().expect("running scivolo-jvm")
}

/// A match type read from TASTy whose case pattern applies a class alias (`IndexedSeq[a]`), also
/// through a user alias of an alias (`L2[a]`), reduces in user code.
#[test]
fn match_types_from_tasty_reduce() {
    let out = root().join("tmp/jvm-test/matchtypes");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("a test directory");
    let (lib, use_source) = (out.join("A_1.scala"), out.join("B_2.scala"));
    std::fs::write(&lib, LIB).expect("a source file");
    std::fs::write(&use_source, USE).expect("a source file");
    let run = compile(&out.join("lib"), None, &lib);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    let run = compile(&out.join("use"), Some(&out.join("lib")), &use_source);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}
