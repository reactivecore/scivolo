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
