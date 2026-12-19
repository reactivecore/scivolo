//! NIR lowered from the TASTy files of `tests/macros/lib/macros.jar` against the Scala Native NIR
//! the jar holds for the same sources.

mod nir_text;

use lower::FromTasty;
use nir_text::{Mask, masked};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use tasty::Universe;

/// Why fresh-name numbers differ: dotty numbers fresh names per compilation unit, and each source
/// of macros.jar (`Macros.scala`, `Parking.scala`, ...) holds several TASTy files; a TASTy file
/// lowered alone numbers its own from 1, as dotty's `-from-tasty` does (case 1).
const FRESH: &str = "fresh names numbered per source, not per TASTy file";
/// Why columns differ, and lines where the tree spans several: dotty does not pickle a span whose
/// start and end are those of its children's, so a point after the start is lost
/// (`PositionPickler`), and its `-from-tasty` run positions such a tree at its start too (case 1).
const POINTS: &str = "points not pickled where the span is the children's";
/// Why the bytes of pickled quotes with the same trees differ: the pickler shares a type it has
/// written before (`SHAREDtype`), which depends on which equal types are the same object in the
/// compiler (case 1).
const SHARING: &str = "types of pickled quotes shared by identity";
/// Why each part a comparison may leave out differs.
const REASONS: [(Mask, &str); 4] = [
    (Mask::FreshNumbers, FRESH),
    (Mask::Columns, POINTS),
    (Mask::Lines, POINTS),
    (Mask::QuoteEncoding, SHARING),
];

/// The TASTy files whose NIR differs from Scala Native's in the parts named (`REASONS`); the
/// columns also in the positions of pickled quotes, which are compared as bytes.
const ACCEPTED: &[(&str, &[Mask])] = &[
    ("macrolib.AnonymousChild", &[Mask::FreshNumbers]),
    ("macrolib.CapturedRefs", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Checks", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Cyclic", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Extending", &[Mask::Columns]),
    ("macrolib.FieldCounter", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.ForwardEnums", &[Mask::Columns]),
    ("macrolib.Inherited", &[Mask::Columns]),
    ("macrolib.Initializing", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.IsUnion", &[Mask::Columns, Mask::QuoteEncoding]),
    ("macrolib.UnionCodec", &[Mask::FreshNumbers, Mask::Columns, Mask::QuoteEncoding]),
    ("macrolib.IntContextLift", &[Mask::FreshNumbers]),
    ("macrolib.Chunk", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.LhReflect", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Macros", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.LocalEnums", &[Mask::FreshNumbers]),
    ("macrolib.Loop", &[Mask::FreshNumbers]),
    ("macrolib.Members", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.MemberTypeTags", &[Mask::FreshNumbers]),
    ("macrolib.Modules", &[Mask::Columns]),
    ("macrolib.SubAnnotations", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Boxed", &[Mask::FreshNumbers, Mask::Columns, Mask::QuoteEncoding]),
    ("macrolib.Overridden", &[Mask::Columns]),
    ("macrolib.OwnedFills", &[Mask::FreshNumbers, Mask::Columns, Mask::QuoteEncoding]),
    ("macrolib.Parameterless", &[Mask::Columns]),
    ("macrolib.Parking", &[Mask::Columns, Mask::QuoteEncoding]),
    ("macrolib.Peeked", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.PolyHoles", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Refusing", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Returns", &[Mask::Columns]),
    ("macrolib.Rpc", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Searches", &[Mask::FreshNumbers, Mask::Columns, Mask::QuoteEncoding]),
    ("macrolib.Shown", &[Mask::FreshNumbers]),
    ("macrolib.Slices", &[Mask::FreshNumbers, Mask::Columns, Mask::QuoteEncoding]),
    ("macrolib.Source", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Supers", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Symbols", &[Mask::FreshNumbers, Mask::Columns, Mask::Lines]),
    ("macrolib.Tally", &[Mask::Columns]),
    ("macrolib.Terms", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.TermRefs", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.TypeHoles", &[Mask::FreshNumbers, Mask::Columns, Mask::QuoteEncoding]),
    ("macrolib.TypeIdentity", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.TypePatterns", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.TypeShapes", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.Universal", &[Mask::Columns]),
    ("macrolib.Warnings", &[Mask::Columns]),
    ("macrolib.labelled", &[Mask::FreshNumbers, Mask::Columns]),
    ("macrolib.traced", &[Mask::FreshNumbers, Mask::Columns]),
];

/// The TASTy files whose NIR is not compared, as they hold a macro call Scala Native expands and
/// a file read from TASTy does not (ADR 0130): the body of a retained macro method, an inlined
/// macro call, is not read and throws; a macro annotation on a local definition is refused.
const NESTED: [&str; 2] = ["macrolib.Retained", "macrolib.Annotated"];

/// The TASTy files lowered but not compared, as their quotes share a type where dotty's write it
/// again, or the reverse, which `QuoteEncoding` does not mask (`SHARING`): a quote of a tuple
/// above 22, a quote of a refinement by a type lambda, a quote with an annotated definition; and one
/// with `synchronized`, whose receiver Scala Native evaluates three times (docs/upstream-bugs.md 96).
const LOWERED_ONLY: [&str; 4] =
    ["macrolib.WideTuples", "macrolib.ReprQuotes", "macrolib.QuotedAnnotated", "macrolib.Held"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The NIR files of jar `jar` by top-level name, e.g. `a.B$`.
fn jar_nir(jar: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar).unwrap()).unwrap();
    let names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    let mut out = BTreeMap::new();
    for name in names {
        let Some(top) = name.strip_suffix(".nir") else { continue };
        let mut bytes = Vec::new();
        zip.by_name(&name).unwrap().read_to_end(&mut bytes).unwrap();
        out.insert(top.replace('/', "."), bytes);
    }
    out
}

/// The library jars followed by `jar`, `None` outside CI without the library.
fn library_and(jar: &Path) -> Option<Vec<PathBuf>> {
    let mut jars = typer::dump::library_jars(&root().join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    jars.push(jar.to_owned());
    Some(jars)
}

/// The NIR text of `class`, lowered from the TASTy file of `top` in `jar`, one definition each.
fn lowered(jar: &str, top: &str, class: &str) -> Option<Vec<String>> {
    let jars = library_and(&root().join(jar))?;
    let mut open = || Universe::open(&jars).unwrap();
    let files = FromTasty::new(&mut open).compile(top).unwrap_or_else(|r| panic!("{}", r.what));
    let file = files.iter().find(|f| f.name == class).unwrap_or_else(|| panic!("{class}"));
    Some(nir_text::decoded(&file.bytes, &[]))
}

#[test]
fn macro_library_lowers_from_tasty_as_scala_native_compiles_it() {
    let jar = root().join("tests/macros/lib/macros.jar");
    let Some(jars) = library_and(&jar) else { return };
    let index = jars.len() - 1;
    let theirs = jar_nir(&jar);
    let mut open = || Universe::open(&jars).unwrap();
    let paths = open().tasty_paths(index);
    let mut failures = Vec::new();
    for path in paths {
        let top = path.strip_suffix(".tasty").unwrap().replace('/', ".");
        if NESTED.contains(&top.as_str()) {
            continue;
        }
        match FromTasty::new(&mut open).compile(&top) {
            Ok(_) if LOWERED_ONLY.contains(&top.as_str()) => {}
            Ok(files) => failures.extend(differences(&top, &files, &theirs)),
            Err(refusal) => failures.push(format!("{top}: refused: {}", refusal.what)),
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n\n"));
}

#[test]
fn quote_pattern_givens_are_numbered_per_file() {
    let jar = "tests/macros/lib/macros.jar";
    let Some(defns) = lowered(jar, "macrolib.TypePatterns", "macrolib.TypePatterns$") else { return };
    let text = defns.join("\n");
    for given in ["<t$given1>", "<t$given2>", "<t$given3>", "<k$given1>", "<v$given1>"] {
        assert!(text.contains(given), "{given} in {text}");
    }
}

#[test]
fn a_retained_macro_method_throws_why_its_body_is_not_read() {
    let jar = "tests/macros/lib/macros.jar";
    let Some(defns) = lowered(jar, "macrolib.Retained", "macrolib.Retained") else { return };
    let signature = "def @macrolib.Retained::greet(java.lang.String): java.lang.String ";
    let greet = defns.iter().find(|d| d.starts_with(signature)).expect("greet");
    let why = "an inlined call of another kind than a call trace (macrolib.Retained.greet$retainedBody)";
    assert!(greet.contains("classalloc @java.lang.InternalError") && greet.contains(why), "{greet}");
}

#[test]
fn a_macro_annotation_on_a_local_definition_is_refused() {
    let Some(jars) = library_and(&root().join("tests/macros/lib/macros.jar")) else { return };
    let mut open = || Universe::open(&jars).unwrap();
    let Err(refusal) = FromTasty::new(&mut open).compile("macrolib.Annotated") else {
        panic!("macrolib.Annotated lowered with its local macro annotation unexpanded")
    };
    assert!(refusal.what.contains("does not support a macro annotation"), "{}", refusal.what);
    for quoted in ["macrolib.QuotedAnnotated", "macrolib.PatternAnnotated"] {
        let lowered = FromTasty::new(&mut open).compile(quoted);
        assert!(lowered.is_ok(), "{}", lowered.err().map(|r| r.what).unwrap_or_default());
    }
}

#[test]
fn a_member_whose_body_is_not_read_throws_why() {
    let Some(defns) = lowered("tests/pickle/probe.jar", "probe.Probe", "probe.Probe$") else { return };
    let nested = defns
        .into_iter()
        .find(|d| d.starts_with("final def @probe.Probe$::nested("))
        .expect("probe.Probe$.nested");
    let why = "\"scivolo: unsupported: unresolved reference read from TASTy (probe.Probe$.nested)\"";
    let throws = ["classalloc @java.lang.InternalError", why, "  throw %"];
    assert!(throws.iter().all(|t| nested.contains(t)), "{nested}");
}

/// The differences of NIR files `files`, lowered from the TASTy file of `top`, from Scala Native's
/// files `theirs`, without the parts `ACCEPTED` names for it.
fn differences(top: &str, files: &[lower::NirFile], theirs: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let masks = ACCEPTED.iter().find(|(t, _)| *t == top).map_or(&[][..], |(_, m)| m);
    let of_file = |name: &&String| name.as_str() == top || name.starts_with(&format!("{top}$"));
    let mut expected: Vec<(String, &Vec<u8>)> =
        theirs.iter().filter(|(n, _)| of_file(n)).map(|(n, b)| (masked(n, masks), b)).collect();
    let mut ours: Vec<(String, &Vec<u8>)> =
        files.iter().map(|f| (masked(&f.name, masks), &f.bytes)).collect();
    expected.sort();
    ours.sort();
    let names = |files: &[(String, &Vec<u8>)]| files.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    if names(&ours) != names(&expected) {
        return vec![format!("{top}: files {:?}, Scala Native {:?}", names(&ours), names(&expected))];
    }
    let mut found = Vec::new();
    while let Some((name, ours)) = ours.pop() {
        let same_name = expected.iter().enumerate().filter(|(_, (n, _))| *n == name);
        let mut compared = same_name.map(|(i, (_, b))| (i, nir_text::difference(ours, b, masks)));
        let (i, d) = compared.find(|(_, d)| d.is_none()).unwrap_or_else(|| {
            let i = expected.iter().position(|(n, _)| *n == name).unwrap();
            (i, nir_text::difference(ours, expected[i].1, masks))
        });
        expected.remove(i);
        if let Some(d) = d {
            let accepted: Vec<&str> =
                REASONS.iter().filter(|(m, _)| masks.contains(m)).map(|(_, r)| *r).collect();
            found.push(format!("{name} (accepted: {accepted:?}): {d}"));
        }
    }
    found
}
