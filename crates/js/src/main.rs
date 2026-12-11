mod cli;
mod library;

use clap::Parser;
use cli::Cli;
use jsgen::Unit;
use jsgen::link;
use jsgen::settings::Settings;
use jvmgen::macro_vm::LazyVm;
use jvmgen::{javac, report};
use lower::Isolated;
use lower::driver;
use macros::Macros;
use std::path::{Path, PathBuf};
use syntax::ast::Span;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::sbt::Dependencies;

fn main() {
    let Cli {
        cp,
        dependency_classpath,
        d: out,
        link,
        module_kind,
        main_class,
        scalac_options: mut options,
        report,
        zinc_api,
        leave_out_refused,
        files,
        quirks,
    } = Cli::parse();
    let quirks = quirks.quirks().unwrap_or_else(|e| fail(&e));
    let cp: Vec<PathBuf> = cp.into_iter().filter(|p| p.exists()).collect();
    let class_path = library::class_path(&cp, dependency_classpath).unwrap_or_else(|e| fail(&e));
    let jars = &class_path.jars;
    let (java, files): (Vec<&String>, Vec<&String>) = files.iter().partition(|f| javac::is_java(f));
    let java_sources = javac::parse(&java).unwrap_or_else(|e| fail(&e));
    let mut open = || {
        let mut u = Universe::open(jars).unwrap_or_else(|e| fail(&format!("opening the library: {e:?}")));
        u.set_jdk(classfile::Jdk::default());
        u.modes.scala_js = true;
        u.use_java_classfiles(&class_path.on_the_jvm)
            .unwrap_or_else(|e| fail(&format!("reading the class files of {jars:?}: {e}")));
        u.use_java_sources(java_sources.clone()).unwrap_or_else(|e| fail(&e));
        u
    };
    let sources = driver::read_sources(&files, &mut options).unwrap_or_else(|e| fail(&e));
    let options: Vec<&str> = options.iter().map(String::as_str).collect();
    let (mut js, options) = Settings::read(&options).unwrap_or_else(|e| fail(&e));
    js.name_sources(&files);
    let mut checked = driver::checked_options(&options).unwrap_or_else(|e| fail(&e));
    if checked.java_output_version.is_some() {
        fail(lower::UNSUPPORTED_JAVA_OUTPUT_VERSION);
    }
    let mut config = checked.config;
    let mut settings = std::mem::take(&mut checked.macros);
    settings.quirks = quirks;
    config.zinc = zinc_api;
    config.semanticdb = checked.semanticdb.is_some();
    let copies = sources.iter().map(|s| SourceFile::new(s.name.clone(), s.text.clone())).collect();
    let library = jars[..jars.len() - cp.len()].to_vec();
    let mut runner = LazyVm::new((Vec::new(), library, cp.clone()), copies, settings);
    let (mut dependencies, mut semanticdb) = (Dependencies::default(), Vec::new());
    let generate = |l: &mut lower::Lower, root, mut pickles: lower::output::Pickles| {
        dependencies = std::mem::take(&mut pickles.dependencies);
        semanticdb = std::mem::take(&mut pickles.semanticdb);
        lower::refusing_panics(Span::NONE, "this unit", || jsgen::unit(l, root, pickles, zinc_api, &js))
    };
    let macros = Some(&mut runner as &mut dyn Macros);
    let compiled =
        lower::compile_isolated(&mut open, &sources, config, macros, (lower::Backend::Js, generate));
    let whole = compiled.is_err();
    let Isolated { out: unit, refused, diags, .. } = compiled.unwrap_or_else(driver::refused_whole);
    for r in refused.iter().filter(|_| !whole) {
        eprintln!("{}: {}", r.file, r.refusal.one_line());
    }
    let warnings = checked.shown_warnings(diags);
    let warned = driver::print_warnings(&sources, &warnings).unwrap_or_else(|e| fail(&e));
    let fatal = checked.fatal_refusal(&warnings).filter(|_| warned);
    if let Some(message) = fatal {
        eprintln!("{message}");
    }
    let failed = !refused.is_empty() || fatal.is_some();
    let written = if !failed || leave_out_refused { &unit.classes[..] } else { &[] };
    if let Some(path) = &report {
        let deps = (&dependencies, &jars[..]);
        let warnings = &warnings.items;
        let run =
            report::Run { given: &files, sources: &sources, written, refused: &refused, warnings, deps };
        report::write(path, &run, fatal).unwrap_or_else(|e| fail(&e));
    }
    if whole {
        fail(&refused[0].refusal.one_line());
    }
    let classes = unit.classes.iter().map(|c| c.name.as_str());
    javac::check_clashes(&java_sources, classes).unwrap_or_else(|e| fail(&e));
    if !failed || leave_out_refused {
        write(&out, &unit);
        if let Some(settings) = &checked.semanticdb {
            let left_out: Vec<&str> = refused.iter().flat_map(|r| r.file.split(", ")).collect();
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

/// Writes the files of `unit` under directory `out`.
fn write(out: &Path, unit: &Unit) {
    for (file, bytes) in unit.files() {
        let path = out.join(file);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).unwrap_or_else(|e| fail(&format!("creating {dir:?}: {e}")));
        }
        std::fs::write(&path, bytes).unwrap_or_else(|e| fail(&format!("writing {path:?}: {e}")));
    }
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1)
}
