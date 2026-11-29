//! The source URIs of scivolo-js's Scala.js IR: the file's `file:` URI as dotty's `JSPositions`
//! names it, rebased by `-scalajs-mapSourceURI`, while the TASTy keeps the path from the
//! working directory.

use std::path::{Path, PathBuf};
use std::process::Output;

const MAIN: &str =
    "package hello\n\nobject Main {\n  def main(args: Array[String]): Unit = println(\"hi\")\n}\n";

/// Makes the directory `tmp/js-test/source-uris/<name>` holding `MAIN` as `Main.scala`; gives
/// its absolute path.
fn test_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/js-test/source-uris").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    std::fs::write(dir.join("Main.scala"), MAIN).expect("a source file");
    dir.canonicalize().expect("an absolute test directory")
}

/// Compiles source `given` with scivolo-js in `dir` under `options`.
fn compile(dir: &Path, given: &str, options: &[&str]) -> Output {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_scivolo-js"));
    command.current_dir(dir).args(options.iter().map(|o| format!("--scalac-option={o}")));
    command.args(["-d", "out", given]).output().expect("running scivolo-js")
}

fn holds(file: &Path, text: &str) -> bool {
    let bytes = std::fs::read(file).expect("an output file");
    bytes.windows(text.len()).any(|w| w == text.as_bytes())
}

#[test]
fn ir_names_the_file_uri_and_tasty_the_relative_path() {
    for name in ["absolute", "relative"] {
        let dir = test_dir(name);
        let absolute = dir.join("Main.scala").display().to_string();
        let run = compile(&dir, if name == "absolute" { &absolute } else { "Main.scala" }, &[]);
        assert!(run.status.success(), "{name}: {}", String::from_utf8_lossy(&run.stderr));
        let uri = format!("file:{absolute}");
        assert!(holds(&dir.join("out/hello/Main.sjsir"), &uri), "{name}: {uri}");
        let tasty = dir.join("out/hello/Main.tasty");
        assert!(holds(&tasty, "Main.scala") && !holds(&tasty, &dir.display().to_string()), "{name}");
    }
}

#[test]
fn map_source_uri_rebases_the_ir_source() {
    let dir = test_dir("mapped");
    let absolute = dir.join("Main.scala").display().to_string();
    let map = format!("-scalajs-mapSourceURI:file:{}/->https://example.com/src/", dir.display());
    let run = compile(&dir, &absolute, &[&map]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let ir = dir.join("out/hello/Main.sjsir");
    assert!(holds(&ir, "https://example.com/src/Main.scala") && !holds(&ir, "file:"));

    let run = compile(&dir, &absolute, &["-scalajs-mapSourceURI:a->b->c"]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.contains("needs one or two URIs"), "{stderr}");
}
