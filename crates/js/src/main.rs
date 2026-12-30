mod cli;
mod library;

use clap::Parser;
use cli::Cli;
use jsgen::link;
use jsgen::settings::Settings;
use jvmgen::macro_vm::LazyVm;
use jvmgen::processes::{self, Group};
use jvmgen::suspended::{self, Output};
use jvmgen::{javac, report};
use library::ClassPath;
use libs::deps::Platform;
use lower::Isolated;
use lower::driver;
use std::collections::HashMap;
use std::path::PathBuf;
use syntax::ast::Span;
use syntax::source::SourceFile;
use tasty::Universe;

/// Allocates the memory of the Rust code; C code keeps the C library's `malloc` (ADR 0209).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let Cli {
        cp,
        libraries,
        dependency_classpath,
        d: out,
        link,
        module_kind,
        main_class,
        scalac_options: mut options,
        report,
        zinc_api,
        leave_out_refused,
        threads,
        processes,
        file_group,
        files,
        quirks,
    } = Cli::parse();
    let fetched = libraries.fetch(Platform::Js).unwrap_or_else(|e| fail(&e));
    let single = file_group.is_some() || link.is_some() || leave_out_refused;
    let scala_files = files.iter().filter(|f| !javac::is_java(f)).count();
    if let Some(count) = processes::count(processes, scala_files).filter(|_| !single) {
        processes::fan_out(count, report.as_deref(), &fetched).unwrap_or_else(|e| fail(&e));
    }
    let cp: Vec<PathBuf> = cp.into_iter().filter(|p| p.exists()).chain(fetched).collect();
    let quirks = quirks.quirks().unwrap_or_else(|e| fail(&e));
    let class_path = library::class_path(&cp, dependency_classpath).unwrap_or_else(|e| fail(&e));
    let jars = &class_path.jars;
    let (java, files): (Vec<&String>, Vec<&String>) = files.iter().partition(|f| javac::is_java(f));
    let java_sources = javac::parse(&java).unwrap_or_else(|e| fail(&e));
    let library_len = jars.len() - cp.len();
    let sources = driver::read_sources(&files, &mut options).unwrap_or_else(|e| fail(&e));
    let options: Vec<&str> = options.iter().map(String::as_str).collect();
    let (mut js, options) = Settings::read(&options).unwrap_or_else(|e| fail(&e));
    js.name_sources(&files);
    let mut checked = driver::checked_options_of_build(&options, zinc_api).unwrap_or_else(|e| fail(&e));
    let java_output_version = checked.java_output_version;
    let mut open = |earlier: &[PathBuf]| {
        let with_earlier = library::class_path(&[earlier, &cp].concat(), dependency_classpath);
        let ClassPath { jars, on_the_jvm } = with_earlier.unwrap_or_else(|e| fail(&e));
        let mut u = Universe::open(&jars).unwrap_or_else(|e| fail(&format!("opening the library: {e:?}")));
        driver::use_jdk(&mut u, java_output_version).unwrap_or_else(|e| fail(&e));
        u.modes.scala_js = true;
        u.use_java_classfiles(&on_the_jvm)
            .unwrap_or_else(|e| fail(&format!("reading the class files of {jars:?}: {e}")));
        u.use_java_sources(java_sources.clone()).unwrap_or_else(|e| fail(&e));
        if !earlier.is_empty() {
            u.set_earlier_run_entry(library_len);
        }
        u
    };
    let threads = checked.threads(threads);
    let mut config = checked.config;
    let mut settings = std::mem::take(&mut checked.macros);
    settings.quirks = quirks;
    config.zinc = zinc_api;
    config.semanticdb = checked.semanticdb.is_some();
    let join = |g| Group::join(g, &sources, (&mut config, &settings)).unwrap_or_else(|e| fail(&e));
    let group = file_group.map(join);
    let copies = sources.iter().map(|s| SourceFile::new(s.name.clone(), s.text.clone())).collect();
    let mut runner = LazyVm::new((Vec::new(), jars[..library_len].to_vec(), cp.clone()), copies, settings);
    let mut generate = |l: &mut lower::Lower, root, pickles| {
        lower::refusing_panics(Span::NONE, "this unit", || jsgen::unit(l, root, pickles, zinc_api, &js))
    };
    let backend = (lower::Backend::Js, &mut generate as &mut suspended::Generate<'_, jsgen::Unit>);
    let compiled = suspended::compile(&mut open, &sources, (config, backend), &mut runner, (&out, threads));
    group.iter().for_each(|g| g.leave_suspended(&compiled));
    let whole = compiled.is_err();
    let (Isolated { out: mut unit, refused, mut diags, .. }, learned) =
        compiled.unwrap_or_else(|r| (driver::refused_whole(r), Default::default()));
    let suspended::Learned { mut dependencies, semanticdb, .. } = learned;
    if let Some(group) = &group {
        group.keep_warnings(&mut diags, &sources).unwrap_or_else(|e| fail(&e));
    }
    let mut warnings = checked.shown_warnings(diags, &sources);
    if let Some(group) = &group {
        let sources_of: HashMap<&str, usize> =
            unit.classes.iter().map(|c| (c.name.as_str(), c.source)).collect();
        let source_of = |f: &jsgen::Output| sources_of.get(f.path.trim_end_matches(".sjsir")).copied();
        if let Some(f) = unit.ir.iter().find(|f| source_of(f).is_none()) {
            fail(&format!(
                "{}: of no class, so not written by a group of processes; use one process",
                f.path
            ));
        }
        unit.ir.retain(|f| source_of(f).is_some_and(|s| group.contains(s)));
        group.keep_classes(&mut unit.classes, &mut dependencies);
        group.keep_warnings(&mut warnings, &sources).unwrap_or_else(|e| fail(&e));
    }
    let fatal = checked.fatal_refusal(&warnings);
    let accepted = refused.is_empty() && fatal.is_none();
    let clash = javac::check_clashes(&java_sources, unit.classes.iter().map(|c| c.name.as_str()));
    let failed = !group.as_ref().map_or(accepted, |g| {
        g.agree(accepted && clash.is_ok(), &Default::default(), &mut warnings).is_some()
    });
    let run =
        driver::Refused { refused: if whole { &[] } else { &refused }, typings: 0, leave_out_refused: false };
    let shown = driver::shown(&run, fatal, (&warnings, &sources)).unwrap_or_else(|e| fail(&e));
    processes::print(&shown, group.as_ref());
    let written = if !failed || leave_out_refused { &unit.classes[..] } else { &[] };
    if let Some(path) = &report {
        let deps = (&dependencies, &jars[..]);
        let warnings = &warnings.items;
        let (written, refused, named_by_tasty) = (&report::products(written), &refused, false);
        let run = report::Run {
            given: &files,
            sources: &sources,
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
    if !failed || leave_out_refused {
        jvmgen::files::write(&out, &unit.files(), threads).unwrap_or_else(|e| fail(&e));
        if let Some(settings) = &checked.semanticdb {
            let mut left_out: Vec<&str> = refused.iter().flat_map(|r| r.file.split(", ")).collect();
            left_out.extend(group.iter().flat_map(|g| g.others(&sources)));
            let found = (semanticdb, &warnings);
            let written = typer::semanticdb::write(&sources, &left_out, found, settings, &out);
            written.unwrap_or_else(|e| fail(&e));
        }
    }
    if failed {
        std::process::exit(1);
    }

    if let Some(mode) = link {
        let main =
            link::main_class(&unit.ir, main_class.as_deref(), module_kind).unwrap_or_else(|e| fail(&e));
        link::link(&out, &cp, main.as_deref(), mode, module_kind).unwrap_or_else(|e| fail(&e));
    }
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1)
}
