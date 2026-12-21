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
