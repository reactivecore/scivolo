mod cli;
mod library;

use clap::Parser;
use cli::Cli;
use jsgen::Unit;
use jsgen::link;
use jsgen::settings::Settings;
use jvmgen::macro_vm::LazyVm;
use jvmgen::{javac, report};
use lower::{FileRefusal, Isolated, Options, Refusal};
use macros::Macros;
use std::path::{Path, PathBuf};
use syntax::ast::Span;
use syntax::diag::{Diagnostics, Level};
use syntax::source::{SourceFile, Sources};
use tasty::Universe;
use typer::sbt::Dependencies;

/// dotty's error ending a run with warnings under `-Werror` (`Reporter.printSummary`).
const WERROR: &str = "No warnings can be incurred under -Werror";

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
        u.scala_js = true;
        u.use_java_classfiles(&class_path.on_the_jvm)
            .unwrap_or_else(|e| fail(&format!("reading the class files of {jars:?}: {e}")));
        u.use_java_sources(java_sources.clone()).unwrap_or_else(|e| fail(&e));
        u
    };
    let sources: Vec<SourceFile> = files
        .iter()
        .map(|f| {
            let text = std::fs::read_to_string(f).unwrap_or_else(|e| fail(&format!("reading {f}: {e}")));
            let directives = lower::directives::directives(&text, "3.9.0");
            let directives = directives.unwrap_or_else(|d| fail(&format!("the typer does not support {d}")));
            options.extend(directives.options.into_iter().map(str::to_owned));
            SourceFile::new(relative_path(f), text)
        })
        .collect();
    let options: Vec<&str> = options.iter().map(String::as_str).collect();
    let (mut js, options) = Settings::read(&options).unwrap_or_else(|e| fail(&e));
    js.name_sources(&files);
    let Options {
        mut config,
        macros: mut settings,
        fatal,
        wconf,
        wconf_warning,
        java_output_version,
        deprecations,
        ..
    } = Options::checked(&options)
        .unwrap_or_else(|o| fail(&format!("the typer does not support option `{o}`")));
    if java_output_version.is_some() {
        fail(lower::UNSUPPORTED_JAVA_OUTPUT_VERSION);
    }
    settings.quirks = quirks;
    config.zinc = zinc_api;
    let copies = sources.iter().map(|s| SourceFile::new(s.name.clone(), s.text.clone())).collect();
    let library = jars[..jars.len() - cp.len()].to_vec();
    let mut runner = LazyVm::new((Vec::new(), library, cp.clone()), copies, settings);
    let nowarn = config.warnings.nowarn;
    let mut dependencies = Dependencies::default();
    let generate = |l: &mut lower::Lower, root, mut pickles: lower::output::Pickles| {
        dependencies = std::mem::take(&mut pickles.dependencies);
        lower::refusing_panics(Span::NONE, "this unit", || jsgen::unit(l, root, pickles, zinc_api, &js))
    };
    let message = |e: &lower::Refusal| e.what.replace("\n  ", " ");
    let macros = Some(&mut runner as &mut dyn Macros);
    let compiled =
        lower::compile_isolated(&mut open, &sources, config, macros, (lower::Backend::Js, generate));
    let whole = compiled.is_err();
    let Isolated { out: unit, refused, diags, .. } = compiled.unwrap_or_else(refused_whole);
    for r in refused.iter().filter(|_| !whole) {
        eprintln!("{}: {}", r.file, message(&r.refusal));
    }
    let warnings = match nowarn {
        true => Diagnostics::default(),
        false => lower::with_deprecations(lower::with_wconf_warning(diags, wconf_warning), deprecations),
    };
    let warned = warn(&sources, &warnings);
    let fatal = (fatal && warned).then_some(if wconf { lower::UNSUPPORTED_FATAL_WARNINGS } else { WERROR });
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
        fail(&message(&refused[0].refusal));
    }
    let classes = unit.classes.iter().map(|c| c.name.as_str());
    javac::check_clashes(&java_sources, classes).unwrap_or_else(|e| fail(&e));
    if !failed || leave_out_refused {
        write(&out, &unit);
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

/// The outcome of a unit refused as a whole for `refusal`, with its warnings.
fn refused_whole(mut refusal: Refusal) -> Isolated<Unit> {
    let diags = std::mem::take(&mut refusal.warnings);
    let refused = vec![FileRefusal { file: String::new(), refusal, typing: 1 }];
    let timings = Default::default();
    Isolated { out: Unit::default(), diags, refused, typings: 1, timings }
}

/// Prints the warnings of `diags` on `sources`, each `warning: FILE:LINE:COLUMN: message`, and
/// tells whether there is one.
fn warn(sources: &[SourceFile], diags: &Diagnostics) -> bool {
    let sources = Sources::new(sources).unwrap_or_else(|e| fail(&e));
    let warnings: Vec<_> = diags.items.iter().filter(|d| d.level == Level::Warning).collect();
    for d in &warnings {
        let at = d.offset.map_or_else(String::new, |o| format!("{}: ", lower::position(&sources, o)));
        eprintln!("warning: {at}{}", d.message);
    }
    !warnings.is_empty()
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

/// Path `f` from the working directory, the source root (dotty's `SourceFile.relativePath`).
fn relative_path(f: &str) -> String {
    let cwd = std::env::current_dir().ok();
    let under = cwd.as_deref().and_then(|cwd| Path::new(f).strip_prefix(cwd).ok());
    under.map_or_else(|| f.to_owned(), |p| p.to_string_lossy().into_owned())
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1)
}
