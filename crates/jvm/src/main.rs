mod cli;
mod inputs;
mod javac;
mod macro_vm;
mod output;
mod report;

use clap::Parser;
use cli::Cli;
use inputs::{library_jars, relative_path};
use jvmgen::ClassBytes;
use lower::{FileRefusal, Isolated, Options, Refusal};
use macro_vm::LazyVm;
use macros::Macros;
use std::path::PathBuf;
use syntax::diag::Diagnostics;
use syntax::source::{SourceFile, Sources};
use tasty::Universe;

/// The JVM backend's generation of a lowered unit's class files.
type Generate =
    fn(&mut lower::Lower, typer::tpd::TNodeId, lower::output::Pickles) -> lower::Result<Vec<ClassBytes>>;

fn main() {
    let Cli {
        cp,
        macro_cp,
        d: out,
        main_class,
        scalalib,
        scalac_options: mut options,
        no_javac,
        report,
        zinc_api,
        leave_out_refused,
        scala2_report,
        files,
    } = Cli::parse();
    let cp: Vec<PathBuf> = cp.into_iter().filter(|p| p.exists()).collect();
    let library = library_jars(scalalib).unwrap_or_else(|e| fail(&e));
    let scala_library = usize::from(!scalalib);
    let jars = [&library[..], &cp].concat();
    let on_the_jvm: Vec<usize> = (0..scala_library).chain(library.len()..jars.len()).collect();
    let (java, files): (Vec<&String>, Vec<&String>) = files.iter().partition(|f| javac::is_java(f));
    let java_sources = javac::parse(&java).unwrap_or_else(|e| fail(&e));
    let mut open = || {
        let mut u = Universe::open(&jars).unwrap_or_else(|e| fail(&format!("opening the library: {e:?}")));
        u.set_jdk(classfile::Jdk::default());
        u.use_java_classfiles(&on_the_jvm)
            .unwrap_or_else(|e| fail(&format!("reading the class files of {jars:?}: {e}")));
        u.use_java_sources(java_sources.clone());
        if scalalib {
            u.set_compiles_scala_library();
            u.set_jdk_17_view();
            if !cp.is_empty() {
                u.set_same_run_jar(library.len());
            }
        }
        u
    };
    if scala2_report {
        open().scala2_report().iter().for_each(|line| println!("{line}"));
        return;
    }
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
    let Options { mut config, macros: settings, fatal, wconf_warning } = Options::checked(&options)
        .unwrap_or_else(|o| fail(&format!("the typer does not support option `{o}`")));
    let nowarn = config.warnings.nowarn;
    let copies = sources.iter().map(|s| SourceFile::new(s.name.clone(), s.text.clone())).collect();
    let mut runner =
        LazyVm { vm: None, macro_cp, library: library.clone(), cp: cp.clone(), sources: copies, settings };
    let generate = if zinc_api { jvmgen::unit_for_zinc as Generate } else { jvmgen::unit };
    let mut dependencies = typer::sbt::Dependencies::default();
    let backend = (lower::Backend::Jvm, |l: &mut lower::Lower, root, mut pickles: lower::output::Pickles| {
        dependencies = std::mem::take(&mut pickles.dependencies);
        generate(l, root, pickles)
    });
    let message = |e: &Refusal| e.what.replace("\n  ", " ");
    config.zinc = zinc_api;
    let compiled =
        lower::compile_isolated(&mut open, &sources, config, Some(&mut runner as &mut dyn Macros), backend);
    let whole = compiled.is_err();
    let Isolated { out: classes, refused, typings, diags } = compiled.unwrap_or_else(refused_whole);
    let warnings = match nowarn {
        true => Diagnostics::default(),
        false => lower::with_wconf_warning(diags, wconf_warning),
    };
    let fatal = (fatal && !warnings.items.is_empty()).then_some(lower::UNSUPPORTED_FATAL_WARNINGS);
    let accepted = refused.is_empty() && fatal.is_none();
    let written = if accepted || leave_out_refused { &classes[..] } else { &[] };
    if let Some(path) = &report {
        let warnings = &warnings.items;
        let deps = (&dependencies, &jars[..]);
        let run =
            report::Run { given: &files, sources: &sources, written, refused: &refused, warnings, deps };
        report::write(path, &run, fatal).unwrap_or_else(|e| fail(&e));
    }
    if whole {
        fail(&message(&refused[0].refusal));
    }
    javac::check_clashes(&java_sources, classes.iter().map(|c| c.name.as_str())).unwrap_or_else(|e| fail(&e));
    let mut entries = output::entries(written);
    if accepted || leave_out_refused {
        output::write(&out, &entries, main_class.as_deref()).unwrap_or_else(|e| fail(&e));
    }
    if accepted && !java.is_empty() && !no_javac {
        let classpath: Vec<PathBuf> = library[..scala_library].iter().cloned().chain(cp).collect();
        let java_classes = javac::compile(&java, &out, &classpath).unwrap_or_else(|e| fail(&e));
        if !java_classes.is_empty() {
            entries.extend(java_classes.iter().map(|(name, bytes)| (name.clone(), &bytes[..])));
            output::write(&out, &entries, main_class.as_deref()).unwrap_or_else(|e| fail(&e));
        }
    }
    if leave_out_refused {
        eprintln!("typings: {typings}");
    }
    for (i, r) in refused.iter().enumerate() {
        if leave_out_refused && (i == 0 || refused[i - 1].typing != r.typing) {
            eprintln!("typing {}", r.typing);
        }
        eprintln!("{}: {}", r.file, message(&r.refusal));
    }
    if let Some(message) = fatal {
        let located = Sources::new(&sources).unwrap_or_else(|e| fail(&e));
        for w in &warnings.items {
            let at = w.offset.map_or_else(String::new, |o| format!("{}: ", lower::position(&located, o)));
            eprintln!("warning: {at}{}", w.message);
        }
        fail(message);
    }
    if !refused.is_empty() {
        std::process::exit(1);
    }
}

/// The outcome of a unit refused as a whole for `refusal`.
fn refused_whole(refusal: Refusal) -> Isolated<Vec<ClassBytes>> {
    let refused = vec![FileRefusal { file: String::new(), refusal, typing: 1 }];
    Isolated { out: Vec::new(), diags: Diagnostics::default(), refused, typings: 1 }
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1)
}
