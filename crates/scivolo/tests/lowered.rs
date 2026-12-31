//! The programs of `tests/programs` (but those `not-lowered.txt` leaves out), some of `tests/jvm` and
//! those of `tests/vm`, run as `scivolo FILE.scala`; the output must equal `<name>.check`.

mod run_limit;

use run_limit::RUN_TIMEOUT_SECS;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The programs of `tests/jvm` that also run through the VM, those Scala Native fails to compile,
/// link or run as we do among them, each its name and main class.
const JVM_PROGRAMS: &[(&str, &str)] = &[
    ("localderivations", "localderivations"),
    ("matchrefusals", "Test"),
    ("guardclasses", "guardclasses"),
    ("fboundedfromproduct", "fboundedfromproduct"),
    ("structuralvalueclass", "structuralvalueclass"),
    ("liftedoverloads", "liftedoverloads"),
    ("nestedlocaltraits", "nestedlocaltraits"),
    ("traitoverridecaptures", "traitoverridecaptures"),
    ("traitoverridesunforced", "traitoverridesunforced"),
    ("traitlazycaptures", "traitlazycaptures"),
    ("traitsupercaptures", "traitsupercaptures"),
    ("boxedoperands", "boxedoperands"),
    ("syncvalue", "syncvalue"),
    ("inlinearggivens", "Inlinearggivens"),
    ("staticassign", "Staticassign"),
    ("staticforwarders", "Staticforwarders"),
    ("staticlocalclasses", "Test"),
    ("inlinemirrors", "Inlinemirrors"),
    ("contextxxl", "Contextxxl"),
    ("boxedcasts", "Boxedcasts"),
    ("pkginit", "Pkginit"),
    ("hkarraynew", "Test"),
    ("keptliteralviews", "keptliteralviews"),
    ("extensiontupling", "extensiontupling"),
    ("nestedmismatchviews", "nestedmismatchviews"),
    ("listedgivenmismatch", "listedgivenmismatch"),
    ("foldedselectors", "foldedselectors"),
    ("unionargresults", "Unionargresults"),
    ("viewargretyped", "viewargretyped"),
    ("sambridgesgeneric", "sambridgesgeneric"),
    ("andqualaccessors", "Andqualaccessors"),
    ("matchresultclass", "matchresultclass"),
    ("lambdaclassnames", "lambdaclassnames"),
    ("refinedprimitives", "Test"),
    ("paramsetters", "Paramsetters"),
    ("targetnamevars", "Targetnamevars"),
    ("traitvalues", "Traitvalues"),
    ("valuevars", "valuevars.Main"),
    ("valueclasshashes", "valueclasshashes"),
    ("opaqueunions", "Main"),
    ("shadowedconversions", "shadowedconversions"),
    ("thisintersectionvalues", "Main"),
    ("nestedintersections", "Main"),
    ("undeterminedqualifiers", "Main"),
    ("implicitoverrides", "Main"),
    ("cyclicbounds", "Main"),
    ("partialouters", "Main"),
    ("constructortries", "Main"),
    ("importcycles", "Main"),
    ("genericlazies", "Genericlazies"),
    ("viewmemberargs", "viewmemberargs"),
    ("overloadmemberargs", "overloadmemberargs"),
    ("overloadextmember", "overloadextmember"),
    ("overloadstructapply", "overloadstructapply"),
    ("overloadtupledapply", "overloadtupledapply"),
    ("valueclasslambdaowner", "valueclasslambdaowner"),
    ("lambdaparamgivens", "lambdaparamgivens"),
    ("opaquepathviews", "opaquepathviews"),
    ("opaquepathmembers", "opaquepathmembers"),
    ("convertedqualifiers", "convertedqualifiers"),
    ("partialmembers", "partialmembers"),
    ("partialhandlers", "partialhandlers"),
    ("typescopegivens", "typescopegivens"),
    ("renamedgivens", "renamedgivens"),
    ("gadtblockcasts", "gadtblockcasts"),
    ("etaresultimplicits", "etaresultimplicits"),
    ("deepenedviews", "deepenedviews"),
    ("extoverloads", "extoverloads"),
    ("gadtmembers", "gadtmembers"),
    ("proxyfunctions", "proxyfunctions"),
    ("singletonselves", "singletonselves"),
    ("calleeparams", "calleeparams"),
    ("boundedcallees", "boundedcallees"),
    ("wildcardtycons", "wildcardtycons"),
    ("typeonlymethods", "typeonlymethods"),
    ("objectvarargs", "objectvarargs"),
    ("unionvarargs", "unionvarargs"),
    ("annotatedprefix", "annotatedprefix"),
    ("typemembergivens", "typemembergivens"),
    ("cyclicmembergivens", "cyclicmembergivens"),
    ("cyclicbranchgivens", "cyclicbranchgivens"),
    ("pathmembers", "pathmembers"),
    ("singletonpaths", "singletonpaths"),
    ("opaquevalueclasses", "Test"),
    ("jointmembers", "jointmembers"),
    ("inlineequality", "inlineequality"),
    ("aliasedcallmembers", "aliasedcallmembers"),
    ("callmemberinlines", "callmemberinlines"),
    ("callmembergivens", "callmembergivens"),
    ("boundedconstructors", "boundedconstructors"),
    ("earlierclausebounds", "earlierclausebounds"),
    ("suitesofgivens", "suitesofgivens"),
    ("checkedcodes", "checkedcodes"),
    ("openselectedmembers", "openselectedmembers"),
    ("summonedcontextfunctions", "summonedcontextfunctions"),
    ("joinedbranchmembers", "joinedbranchmembers"),
    ("joinedresultmembers", "joinedresultmembers"),
    ("joineddependentcalls", "joineddependentcalls"),
    ("dependentresultgivens", "dependentresultgivens"),
    ("refiningparams", "refiningparams"),
    ("laterclausebounds", "laterclausebounds"),
    ("declaredunionbounds", "declaredunionbounds"),
    ("boundedcallmembers", "boundedcallmembers"),
    ("joinedcallmembers", "joinedcallmembers"),
    ("aftertyperadapts", "aftertyperadapts"),
    ("pathresultargs", "pathresultargs"),
    ("adaptedviews", "adaptedviews"),
    ("givenextensionargs", "givenextensionargs"),
    ("functionparamgivens", "functionparamgivens"),
    ("cyclicfunctiongivens", "cyclicfunctiongivens"),
    ("iarrayspreads", "iarrayspreads"),
    ("nestedopaqueinlines", "nestedopaqueinlines"),
    ("nothingoperands", "nothingoperands"),
    ("intersectionimports", "intersectionimports"),
    ("convertedusings", "convertedusings"),
    ("tupledreferences", "tupledreferences"),
    ("wildcardtuplelambdas", "wildcardtuplelambdas"),
    ("curriedtuplelambdas", "curriedtuplelambdas"),
    ("pretypedarguments", "pretypedarguments"),
    ("blocksams", "blocksams"),
    ("candidateorder", "candidateorder"),
    ("misfitviews", "misfitviews"),
    ("numericviews", "numericviews"),
    ("convertedconstants", "convertedconstants"),
    ("numericoverany", "numericoverany"),
    ("polyfunctiongivens", "polyfunctiongivens"),
    ("objectparents", "objectparents"),
    ("failedassignments", "failedassignments"),
    ("usingfunctionvalues", "usingfunctionvalues"),
    ("synthesizednames", "synthesizednames"),
    ("packageobjectvars", "packageobjectvars"),
    ("tupleconstructormirrors", "tupleconstructormirrors"),
    ("arraysequences", "arraysequences"),
    ("refinementimports", "refinementimports"),
    ("laterdeferredgivens", "laterdeferredgivens"),
    ("deepclasses", "deepclasses"),
    ("targetnameparams", "targetnameparams"),
    ("companionwildcards", "companionwildcards"),
    ("lazyconstants", "lazyconstants"),
    ("unusedmatchtypes", "unusedmatchtypes"),
    ("renamingimports", "renamingimports"),
    ("constantreferences", "constantreferences"),
    ("aliasedsams", "aliasedsams"),
    ("relatedunions", "relatedunions"),
    ("refinedsams", "refinedsams"),
    ("laterclassaliases", "laterclassaliases"),
    ("laterexpectedtypes", "laterexpectedtypes"),
    ("objectboundviews", "objectboundviews"),
    ("pathcandidates", "pathcandidates"),
    ("aliasedmembers", "aliasedmembers"),
    ("environmentchains", "environmentchains"),
    ("nestedboundedcalls", "nestedboundedcalls"),
    ("nestedaliases", "nestedaliases"),
    ("calledmembers", "calledmembers"),
    ("refinementbounds", "refinementbounds"),
    ("selfboundedmembers", "selfboundedmembers"),
    ("inlinemembertypes", "inlinemembertypes"),
    ("membersettling", "membersettling"),
    ("opaqueobjectinits", "opaqueobjectinits"),
    ("issueexamples", "issueexamples"),
    ("dependentusingextensions", "dependentusingextensions"),
    ("openinlinecalls", "openinlinecalls"),
    ("bynamedivergence", "bynamedivergence"),
    ("overloadedconversionmembers", "overloadedconversionmembers"),
    ("implicitmethodvalues", "implicitmethodvalues"),
    ("improvedinstances", "improvedinstances"),
    ("conversionsbesideextensions", "conversionsbesideextensions"),
    ("polyboxedresults", "polyboxedresults"),
    ("blockarguments", "blockarguments"),
    ("opaquenews", "opaquenews"),
    ("assignmentcalls", "assignmentcalls"),
    ("unionpathmembers", "unionpathmembers"),
    ("reordereddependents", "reordereddependents"),
    ("boundpatterns", "boundpatterns"),
    ("classparentcycles", "classparentcycles"),
    ("boundedmembers", "boundedmembers"),
    ("opaqueclassinlines", "opaqueclassinlines"),
    ("usingresults", "usingresults"),
    ("repeateddependents", "repeateddependents"),
    ("notfoundmembers", "notfoundmembers"),
    ("contextdefaults", "contextdefaults"),
    ("inlinefunctionargs", "inlinefunctionargs"),
    ("throwsresults", "throwsresults"),
    ("contexttuples", "contexttuples"),
    ("polyopenbounds", "polyopenbounds"),
    ("sinkbounds", "sinkbounds"),
    ("kindsofmembers", "kindsofmembers"),
    ("hiddenextensions", "hiddenextensions"),
    ("capturedpredicates", "capturedpredicates"),
    ("polypaths", "polypaths"),
    ("polycontextfunctions", "polycontextfunctions"),
    ("checkedunknownnames", "checkedunknownnames"),
    ("inlinefunctionresults", "inlinefunctionresults"),
    ("retriedcalls", "Test"),
    ("extensionfallbacks", "Test"),
    ("repeatederrors", "Test"),
    ("retriedargs", "Test"),
    ("retypederrors", "Test"),
    ("polyinferredresults", "polyinferredresults"),
    ("wildcardarguments", "wildcardarguments"),
    ("dependentoverloads", "dependentoverloads"),
    ("polykindevidence", "polykindevidence"),
];

#[test]
fn lowered_programs_print_what_scala_native_prints() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/programs");
    let (programs, _) = discovered_programs(&dir);
    prints_the_checks(&dir, "lowered-cache", &with_their_own_name(&programs));
}

#[test]
fn programs_left_out_of_run_fail() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/programs");
    let (_, denied) = discovered_programs(&dir);
    let Some(failures) = failures(&dir, "denied-cache", &with_their_own_name(&denied)) else { return };
    let passed: Vec<&String> =
        denied.iter().filter(|p| !failures.iter().any(|f| f.starts_with(&format!("{p}: ")))).collect();
    assert!(passed.is_empty(), "not-lowered.txt leaves out of `run` what passes: {passed:?}");
}

fn with_their_own_name(programs: &[String]) -> Vec<(&str, &str)> {
    programs.iter().map(|p| (p.as_str(), p.as_str())).collect()
}

/// Lists the programs in `dir` but those `not-lowered.txt` leaves out of `run`, and the latter.
fn discovered_programs(dir: &Path) -> (Vec<String>, Vec<String>) {
    let entries = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap());
    let mut programs: Vec<String> = entries
        .filter(|e| e.file_type().unwrap().is_dir())
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    let lines = std::fs::read_to_string(dir.join("not-lowered.txt")).unwrap();
    let mut denied = Vec::new();
    for line in lines.lines().filter(|l| !l.starts_with('#')) {
        let [check, program, _reason] =
            line.splitn(3, ' ').collect::<Vec<_>>().try_into().expect("a check, a program and a reason");
        let (name, class) = program.split_once('/').map_or((program, None), |(p, c)| (p, Some(c)));
        assert!(programs.iter().any(|p| p == name), "not-lowered.txt: no program {name}");
        assert!(["run", "nir"].contains(&check), "not-lowered.txt: no check {check}");
        assert!(check == "nir" || class.is_none(), "not-lowered.txt: {program} runs or not as a whole");
        if check == "run" {
            programs.retain(|p| p != program);
            denied.push(program.to_string());
        }
    }
    (programs, denied)
}

#[test]
fn programs_scala_native_fails_on_print_what_the_jvm_prints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(&root.join("tests/jvm"), "jvm-programs-cache", JVM_PROGRAMS);
}

#[test]
fn allocations_in_a_safe_zone_go_to_the_zone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(
        &root.join("tests/vm"),
        "vm-programs-cache",
        &[("safezone", "scala.scalanative.safezone")],
    );
}

#[test]
fn a_trait_calls_object_s_protected_clone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(&root.join("tests/vm"), "vm-clone-cache", &[("traitclone", "traitclone")]);
}

#[test]
fn forwarded_type_parameters_with_a_lower_and_a_parameter_upper_bound_are_inferred() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(
        &root.join("tests/vm"),
        "vm-forwarded-cache",
        &[("forwardedbounds", "forwardedbounds")],
    );
}

#[test]
fn extern_runtime_overloads_convert_their_arguments_as_their_bodies_or_are_refused() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(
        &root.join("tests/aot"),
        "extern-overloads-cache",
        &[("externoverloads", "externoverloads"), ("externrefused", "externrefused")],
    );
}

#[test]
fn synchronized_evaluates_its_receiver_once() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(&root.join("tests/aot"), "synconce-cache", &[("synconce", "synconce")]);
}

#[test]
fn c_structs_and_arrays_keep_the_memory_they_point_into() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(&root.join("tests/aot"), "struct-kept-cache", &[("structkept", "structkept")]);
}

#[test]
fn stackalloc_allocates_at_least_its_computed_size() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(
        &root.join("tests/aot"),
        "stackalloc-sizes-cache",
        &[("stackallocsizes", "stackallocsizes")],
    );
}

#[test]
fn uuids_and_secure_randoms_read_the_os() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(&root.join("tests/aot"), "secure-random-cache", &[("securerandom", "securerandom")]);
}

/// Requires no `failures` of `programs`.
fn prints_the_checks(dir: &Path, cache: &str, programs: &[(&str, &str)]) {
    let failures = failures(dir, cache, programs).unwrap_or_default();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Runs each of `programs`, its name and main class, from `dir`/`<name>/<name>.scala` and compares
/// its output with `<name>.check` beside it; the compiled scripts go to `cache`. Returns a line
/// `<name>: …` for each that fails, or None without the library jars.
fn failures(dir: &Path, cache: &str, programs: &[(&str, &str)]) -> Option<Vec<String>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let libs = root.join("ref/libs");
    if !typer::dump::library_jars(&libs)[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    let cache = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(cache);
    let _ = std::fs::remove_dir_all(cache.join("scripts"));
    let images = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("images");
    libimage::cache::share_images(&images, &cache);
    let failures = Mutex::new(Vec::new());
    in_parallel(programs, |&(program, main)| {
        let dir = dir.join(program);
        let run = Command::new(env!("CARGO_BIN_EXE_scivolo"))
            .env("SCIVOLO_LIBS", &libs)
            .env("SCIVOLO_CACHE", &cache)
            .env("SCIVOLO_TIMEOUT", RUN_TIMEOUT_SECS)
            .args(["--main", main])
            .arg(dir.join(format!("{program}.scala")))
            .output()
            .unwrap();
        let (stdout, stderr) = (String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        let expected = std::fs::read_to_string(dir.join(format!("{program}.check"))).unwrap();
        let failure = match run.status.success() {
            true if stdout == expected => return,
            true => format!("{program}: expected\n{expected}\ngot\n{stdout}"),
            false => format!("{program}: {stderr}"),
        };
        failures.lock().unwrap().push(failure);
    });
    libimage::cache::share_images(&cache, &images);

    Some(failures.into_inner().unwrap())
}

/// Runs `check` on each of `items`, on as many threads as there are cores.
fn in_parallel<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    check(item);
                }
            });
        }
    });
}
