//! Match types read from TASTy in a mismatch: refused where they may still reduce.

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
";

/// A use dotty compiles (`i14921` of dotty's `tests/pos`).
const USE: &str = "import poly.*\ndef failing: Tuple1[Label] = Sized(new Label(\"foo\"))\n";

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

/// A mismatch whose found type holds a match type read from TASTy that may still reduce is
/// refused, not reported as dotty's type mismatch.
#[test]
fn mismatches_with_match_types_from_tasty_that_may_reduce_are_refused() {
    let out = root().join("tmp/jvm-test/matchtypes");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("a test directory");
    let (lib, use_source) = (out.join("A_1.scala"), out.join("B_2.scala"));
    std::fs::write(&lib, LIB).expect("a source file");
    std::fs::write(&use_source, USE).expect("a source file");
    let run = compile(&out.join("lib"), None, &lib);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    let run = compile(&out.join("use"), Some(&out.join("lib")), &use_source);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("the typer does not support adaptation dotty may make"), "{stderr}");
}
