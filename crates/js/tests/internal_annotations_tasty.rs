//! The internal annotations the TASTy scivolo-js writes gives JS types and their members.

use std::path::Path;
use std::process::Command;

/// The program with native and non-native JS types and a Scala class.
const PROGRAM: &str = "tests/js/jsinternalannotations/jsinternalannotations.scala";

/// The output directory, from the repository root.
const OUT: &str = "tmp/js-test/internal-annotations-tasty";

const JS_TYPE: &str = "JSType";
const EXPOSED: &str = "ExposedJSMember";
const OPTIONAL: &str = "JSOptional";

/// Each class of `PROGRAM` with the internal annotations dotty's TASTy of it names.
const EXPECTED: [(&str, &[&str]); 8] = [
    ("Bag", &[JS_TYPE]),
    ("Opts", &[JS_TYPE, EXPOSED, OPTIONAL]),
    ("Shape", &[JS_TYPE]),
    ("Circle", &[JS_TYPE]),
    ("Holder", &[JS_TYPE, EXPOSED]),
    ("Registry", &[JS_TYPE, EXPOSED]),
    ("Plain", &[]),
    ("JsInternalAnnotations", &[]),
];

/// Tells whether `bytes` contains `part`.
fn contains(bytes: &[u8], part: &str) -> bool {
    bytes.windows(part.len()).any(|w| w == part.as_bytes())
}

#[test]
fn js_types_and_members_are_pickled_with_their_internal_annotations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let _ = std::fs::remove_dir_all(root.join(OUT));
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .current_dir(&root)
        .args(["-d", OUT, PROGRAM])
        .output()
        .expect("scivolo-js runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    for (class, expected) in EXPECTED {
        let tasty = std::fs::read(root.join(OUT).join(format!("{class}.tasty"))).expect("a TASTy file");
        for annotation in [JS_TYPE, EXPOSED, OPTIONAL] {
            let named = contains(&tasty, annotation);
            assert_eq!(named, expected.contains(&annotation), "{class}.tasty naming {annotation}");
        }
    }
}
