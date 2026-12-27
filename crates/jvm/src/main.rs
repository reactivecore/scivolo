mod cli;
mod inputs;
mod output;

use clap::Parser;
use cli::Cli;
use inputs::library_jars;
use jvmgen::macro_vm::LazyVm;
use jvmgen::processes::{self, Group};
use jvmgen::{ClassBytes, files, javac, report, suspended};
use libs::deps::Platform;
use lower::Isolated;
use lower::driver::{self, Refused};
use std::path::PathBuf;
use syntax::ast::Span;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::timings::{Stage, Started};
use typer::timings_json::FileSize;

/// The JVM backend's generation of a lowered unit's class files.
type Generate =
    fn(&mut lower::Lower, typer::tpd::TNodeId, lower::output::Pickles) -> lower::Result<Vec<ClassBytes>>;

fn main() {
    let Cli {
        cp,
        libraries,
        macro_cp,
        d: out,
        main_class,
        scalalib,
        scalac_options: mut options,
        no_javac,
        report,
        zinc_api,
        tasty_only,
        leave_out_refused,
        scala2_report,
        print_timings,
        timings_json,
        threads,
        processes,
        file_group,
        files,
        quirks,
    } = Cli::parse();
    let fetched = libraries.fetch(Platform::Jvm).unwrap_or_else(|e| fail(&e));
    let to_jar = out.extension().is_some_and(|e| e == "jar");
    let javac_runs = !no_javac && !tasty_only && files.iter().any(|f| javac::is_java(f));
    let single = file_group.is_some() || to_jar || javac_runs || scala2_report || leave_out_refused;
    let scala_files = files.iter().filter(|f| !javac::is_java(f)).count();
    if let Some(count) = processes::count(processes, scala_files).filter(|_| !single) {
        let failed = processes::fan_out(count, report.as_deref(), &fetched).unwrap_or_else(|e| fail(&e));
        std::process::exit(i32::from(failed));
    }
    let cp: Vec<PathBuf> = cp.into_iter().filter(|p| p.exists()).chain(fetched).collect();
    let quirks = quirks.quirks().unwrap_or_else(|e| fail(&e));
    let begun = Started::now();
    let library = library_jars(scalalib).unwrap_or_else(|e| fail(&e));
    let scala_library = usize::from(!scalalib);
    let (java, files): (Vec<&String>, Vec<&String>) = files.iter().partition(|f| javac::is_java(f));
    let java_sources = javac::parse(&java).unwrap_or_else(|e| fail(&e));
    let sources = driver::read_sources(&files, &mut options).unwrap_or_else(|e| fail(&e));
    let options: Vec<&str> = options.iter().map(String::as_str).collect();
    let mut checked = driver::checked_options(&options).unwrap_or_else(|e| fail(&e));
    let (mut config, java_output_version) = (checked.config, checked.java_output_version);
    let mut settings = std::mem::take(&mut checked.macros);
    settings.quirks = quirks;
    let jdk = || match java_output_version {
        Some(release) => classfile::Jdk::of_release(release)
            .unwrap_or_else(|e| fail(&format!("the typer does not support `-java-output-version`: {e}"))),
        None => classfile::Jdk::default(),
    };
    let mut open = |earlier: &[PathBuf]| {
        let jars = [&library[..], earlier, &cp].concat();
        let on_the_jvm: Vec<usize> = (0..scala_library).chain(library.len()..jars.len()).collect();
        let mut u = Universe::open(&jars).unwrap_or_else(|e| fail(&format!("opening the library: {e:?}")));
        u.set_jdk(jdk());
        if timings_json.is_some() {
            u.start_profile();
        }
        u.use_java_classfiles(&on_the_jvm)
            .unwrap_or_else(|e| fail(&format!("reading the class files of {jars:?}: {e}")));
        u.use_java_sources(java_sources.clone()).unwrap_or_else(|e| fail(&e));
        if tasty_only {
            u.set_tasty_only();
        }
        if !earlier.is_empty() {
            u.set_earlier_run_entry(library.len());
        }
        if scalalib {
            u.set_compiles_scala_library();
            u.set_jdk_17_view();
            if !cp.is_empty() {
                u.set_same_run_jar(library.len() + earlier.len());
            }
        }
        u
    };
    if scala2_report {
        open(&[]).scala2_report().iter().for_each(|line| println!("{line}"));
        return;
    }
    let threads = checked.threads(threads);
    let nowarn = config.warnings.nowarn;
    let copies = sources.iter().map(|s| SourceFile::new(s.name.clone(), s.text.clone())).collect();
    let mut runner = LazyVm::new((macro_cp, library.clone(), cp.clone()), copies, settings);
    let generate: Generate = match (tasty_only, zinc_api) {
        (true, _) => jvmgen::tasty_only,
        (false, true) => jvmgen::unit_for_zinc,
        (false, false) => jvmgen::unit,
    };
    let mut generate = |l: &mut lower::Lower, root, pickles| {
        lower::refusing_panics(Span::NONE, "this unit", || generate(l, root, pickles))
    };
    config.zinc = zinc_api;
    config.semanticdb = checked.semanticdb.is_some();
    config.file_group = file_group;
    let group = file_group.map(|g| Group::new(g, &sources));
    let backend = (lower::Backend::Jvm, &mut generate as &mut suspended::Generate<'_, Vec<ClassBytes>>);
    let compiled = suspended::compile(&mut open, &sources, (config, backend), &mut runner, (&out, threads));
    let jars = [&library[..], &cp].concat();
    let whole = compiled.is_err();
    let (Isolated { out: mut classes, refused, typings, diags, mut timings }, learned) =
        compiled.unwrap_or_else(|r| (driver::refused_whole(r), Default::default()));
    let suspended::Learned { mut dependencies, semanticdb } = learned;
    if let Some(release) = java_output_version {
        classes.iter_mut().for_each(|c| classfile::set_release(&mut c.bytes, release));
    }
    let mut warnings = checked.shown_warnings(diags, &sources);
    if !nowarn && !tasty_only {
        output::warn_case_collisions(&classes, &sources, &mut warnings);
    }
    if let Some(group) = &group {
        group.keep_classes(&mut classes, &mut dependencies);
        group.keep_warnings(&mut warnings, &sources).unwrap_or_else(|e| fail(&e));
    }
    let fatal = checked.fatal_refusal(&warnings);
    let accepted = refused.is_empty() && fatal.is_none();
    let clash = javac::check_clashes(&java_sources, classes.iter().map(|c| c.name.as_str()));
    let accepted = group.as_ref().map_or(accepted, |g| g.agree(accepted && clash.is_ok()));
    let written = if accepted || leave_out_refused { &classes[..] } else { &[] };
    if let Some(path) = &report {
        let warnings = &warnings.items;
        let deps = (&dependencies, &jars[..]);
        let java_files = java_sources.files().iter().map(|(n, t)| SourceFile::new(n.clone(), t.clone()));
        let located: Vec<SourceFile> = sources.iter().cloned().chain(java_files).collect();
        let given: Vec<&String> = files.iter().chain(&java).copied().collect();
        let (written, refused, named_by_tasty) = (&report::products(written), &refused, false);
        let run = report::Run {
            given: &given,
            sources: &located,
            written,
            refused,
            warnings,
            deps,
            named_by_tasty,
        };
        report::write(path, &run, fatal).unwrap_or_else(|e| fail(&e));
    }
    if whole {
        fail(&refused[0].refusal.one_line());
    }
    clash.unwrap_or_else(|e| fail(&e));
    let mut entries = files::class_files(written);
    let start = Started::now();
    if accepted || leave_out_refused {
        output::write(&out, &entries, (main_class.as_deref(), threads)).unwrap_or_else(|e| fail(&e));
        if let Some(settings) = &checked.semanticdb {
            let mut left_out: Vec<&str> = refused.iter().flat_map(|r| r.file.split(", ")).collect();
            left_out.extend(group.iter().flat_map(|g| g.others(&sources)));
            let found = (semanticdb, &warnings);
            let written = typer::semanticdb::write(&sources, &left_out, found, settings, &out);
            written.unwrap_or_else(|e| fail(&e));
        }
    }
    timings.add(Stage::Writing, start);
    if accepted && !java.is_empty() && !no_javac && !tasty_only {
        let start = Started::now();
        let classpath: Vec<PathBuf> = library[..scala_library].iter().cloned().chain(cp).collect();
        let java_classes =
            javac::compile(&java, &out, (&classpath, java_output_version)).unwrap_or_else(|e| fail(&e));
        timings.add(Stage::Javac, start);
        if !java_classes.is_empty() {
            let start = Started::now();
            entries.extend(java_classes.iter().map(|(name, bytes)| (name.clone(), &bytes[..])));
            output::write(&out, &entries, (main_class.as_deref(), threads)).unwrap_or_else(|e| fail(&e));
            timings.add(Stage::Writing, start);
        }
    }
    if let Some(path) = &timings_json {
        let size = |s: &SourceFile| FileSize {
            name: s.name.clone(),
            lines: s.text.lines().count(),
            bytes: s.text.len(),
        };
        let sizes: Vec<FileSize> = sources.iter().map(size).collect();
        std::fs::write(path, timings.json(begun.elapsed(), &sizes)).unwrap_or_else(|e| fail(&e.to_string()));
    }
    if print_timings {
        timings.lines(begun.elapsed()).iter().for_each(|line| eprintln!("{line}"));
    }
    let run = Refused { refused: &refused, typings, leave_out_refused };
    let shown = driver::shown(&run, fatal, (&warnings, &sources)).unwrap_or_else(|e| fail(&e));
    processes::print(&shown, group.as_ref());
    if fatal.is_some() || !refused.is_empty() {
        std::process::exit(1);
    }
}

/// Prints `message` and ends the process with status 1.
fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1)
}
