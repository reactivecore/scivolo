//! Macro runs parked in their implicit searches (ADR 0156): each expansion of
//! `tests/macros/lib/Parking.scala` runs once, also nested and failing ones, and a collection
//! while a run is parked keeps what the run holds. One VM per test binary.

use macros::VmMacros;
use std::path::Path;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::{dump_with, library_jars};
use vm::{Classpath, Vm};

/// A program, what its dump holds, and how many expansions and parks it makes.
struct Case {
    name: &'static str,
    source: String,
    holds: &'static str,
    expansions: u32,
    parks: u32,
}

/// The classes `C1` to `Cn` with a `Showing` and a `Label` each, and `Showing`s of all of them.
fn classes(n: u32, showing: bool) -> String {
    let one = |i| match showing {
        true => format!("class C{i}\ngiven Showing[C{i}] with {{ def show = \"C{i}\" }}\n"),
        false => format!("class C{i}\ngiven Label[C{i}] with {{ def label = \"C{i}\" }}\n"),
    };
    let all = (1..=n).map(|i| format!("C{i} *: ")).collect::<String>();
    format!("import macrolib.*\n{}type All = {all}EmptyTuple\n", (1..=n).map(one).collect::<String>())
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "seventy searches",
            source: format!("{}object Test:\n  val all = Parking.shows[All]\n", classes(70, true)),
            holds: "given_Showing_C70",
            expansions: 1,
            parks: 70,
        },
        Case {
            name: "nested, collecting",
            source: format!(
                "{}import Parking.labelled\nobject Test:\n  val sum = Parking.keptSum[All]\n",
                classes(2, false)
            ),
            holds: "12497500",
            expansions: 3,
            parks: 4,
        },
        Case {
            name: "diverging",
            source: "import macrolib.*\nobject Test:\n  val d = Parking.diverges\n".into(),
            holds: "false",
            expansions: 1,
            parks: 1,
        },
        Case {
            name: "throwing after a search",
            source: "import macrolib.*\nobject Test:\n  val n = Parking.failsAfter[Ordering[Int]]\n".into(),
            holds: "java.lang.IllegalStateException: after the search",
            expansions: 1,
            parks: 1,
        },
        Case {
            name: "a monitor the parked run holds",
            source: "import macrolib.*\nobject Test:\n  val s = Parking.locked\n".into(),
            holds: "held",
            expansions: 2,
            parks: 1,
        },
        Case {
            name: "a module the parked run constructs",
            source: "import macrolib.*\nobject Test:\n  val s = Parking.initializing\n".into(),
            holds: "peeked null",
            expansions: 2,
            parks: 1,
        },
        Case {
            name: "a search the typer refuses",
            source: "import macrolib.*\nobject Test:\n  val s = Parking.shows[Refusing *: EmptyTuple]\n"
                .into(),
            holds: "unsupported implicit candidate outside the subset",
            expansions: 2,
            parks: 1,
        },
    ]
}

fn run() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = root.join("tests/macros/lib/macros.jar");
    let image = libs::image(&libs::jars()?).map_err(|e| e.to_string())?;
    let mut tasty = library_jars(&root.join("ref/libs"));
    tasty.push(lib.clone());
    let classpath = Classpath::with_image(&[lib], image).map_err(|e| e.to_string())?;
    let mut vm = Vm::new(classpath).map_err(|e| e.to_string())?;
    let mut failures = Vec::new();
    for case in cases() {
        let mut u = Universe::open(&tasty).map_err(|e| e.to_string())?;
        let source = SourceFile::new(format!("{}.scala", case.name), case.source.as_str());
        let sources = vec![SourceFile::new(source.name.clone(), case.source.as_str())];
        let before = (vm.macro_expansions(), vm.macro_parks());
        let mut runner = VmMacros { vm: &mut vm, sources, settings: Default::default() };
        let dump = dump_with(&mut u, &source, &[], (false, true), Some(&mut runner));
        let made = (vm.macro_expansions() - before.0, vm.macro_parks() - before.1);
        if !dump.contains(case.holds) || made != (case.expansions, case.parks) {
            let expected = (case.expansions, case.parks);
            failures
                .push(format!("{}: (expansions, parks) {made:?}, expected {expected:?}\n{dump}", case.name));
        }
    }
    match failures.is_empty() {
        true => Ok(()),
        false => Err(failures.join("\n")),
    }
}

#[test]
fn each_expansion_runs_once() {
    let run = std::thread::Builder::new().stack_size(1 << 30).spawn(run);
    match run.unwrap().join().unwrap() {
        Err(e) if e.contains("or the Coursier cache") && std::env::var_os("CI").is_none() => {
            eprintln!("skipped: Scala Native libraries are not in the Coursier cache");
        }
        run => run.unwrap(),
    }
}
