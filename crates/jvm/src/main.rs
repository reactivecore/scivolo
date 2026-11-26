mod cli;
mod inputs;
mod javac;
mod macro_vm;
mod output;
mod problems;
mod report;
mod suspended;

use clap::Parser;
use cli::Cli;
use inputs::{library_jars, relative_path};
use jvmgen::ClassBytes;
use lower::{FileRefusal, Isolated, Options, Refusal};
use macro_vm::LazyVm;
use problems::fail;
use std::path::PathBuf;
use syntax::diag::Diagnostics;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::timings::{Stage, Started, Timings};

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
        print_timings,
        threads,
        files,
    } = Cli::parse();
    let begun = Started::now();
    let cp: Vec<PathBuf> = cp.into_iter().filter(|p| p.exists()).collect();
    let library = library_jars(scalalib).unwrap_or_else(|e| fail(&e));
    let scala_library = usize::from(!scalalib);
    let (java, files): (Vec<&String>, Vec<&String>) = files.iter().partition(|f| javac::is_java(f));
    let java_sources = javac::parse(&java).unwrap_or_else(|e| fail(&e));
    let mut open = |earlier: &[PathBuf]| {
        let jars = [&library[..], earlier, &cp].concat();
        let on_the_jvm: Vec<usize> = (0..scala_library).chain(library.len()..jars.len()).collect();
        let mut u = Universe::open(&jars).unwrap_or_else(|e| fail(&format!("opening the library: {e:?}")));
        u.set_jdk(classfile::Jdk::default());
        u.use_java_classfiles(&on_the_jvm)
            .unwrap_or_else(|e| fail(&format!("reading the class files of {jars:?}: {e}")));
        u.use_java_sources(java_sources.clone());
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
    let Options { mut config, macros: settings, fatal, wconf_warning, backend_parallelism } =
        Options::checked(&options)
            .unwrap_or_else(|o| fail(&format!("the typer does not support option `{o}`")));
    let threads = threads.map(usize::from).or(backend_parallelism).unwrap_or(typer::workers::DEFAULT_THREADS);
    let nowarn = config.warnings.nowarn;
    let copies = sources.iter().map(|s| SourceFile::new(s.name.clone(), s.text.clone())).collect();
    let mut runner =
        LazyVm { vm: None, macro_cp, library: library.clone(), cp: cp.clone(), sources: copies, settings };
    let generate = if zinc_api { jvmgen::unit_for_zinc as Generate } else { jvmgen::unit };
    let mut dependencies = typer::sbt::Dependencies::default();
    let mut generate = |l: &mut lower::Lower, root, mut pickles: lower::output::Pickles| {
        dependencies = std::mem::take(&mut pickles.dependencies);
        generate(l, root, pickles)
    };
    config.zinc = zinc_api;
    let earlier = out.with_extension(suspended::EARLIER_DIR);
    let backend = (lower::Backend::Jvm, &mut generate as &mut suspended::Backend<'_>);
    let compiled =
        suspended::compile(&mut open, &sources, (config, backend), &mut runner, (&earlier, threads));
    let jars = [&library[..], &cp].concat();
    let whole = compiled.is_err();
    let Isolated { out: classes, refused, typings, diags, mut timings } =
        compiled.unwrap_or_else(refused_whole);
    let mut warnings = match nowarn {
        true => Diagnostics::default(),
        false => lower::with_wconf_warning(diags, wconf_warning),
    };
    if !nowarn {
        output::warn_case_collisions(&classes, &sources, &mut warnings);
    }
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
        fail(&problems::message(&refused[0].refusal));
    }
    javac::check_clashes(&java_sources, classes.iter().map(|c| c.name.as_str())).unwrap_or_else(|e| fail(&e));
    let mut entries = output::entries(written);
    let start = Started::now();
    if accepted || leave_out_refused {
        output::write(&out, &entries, (main_class.as_deref(), threads)).unwrap_or_else(|e| fail(&e));
    }
    timings.add(Stage::Writing, start);
    if accepted && !java.is_empty() && !no_javac {
        let start = Started::now();
        let classpath: Vec<PathBuf> = library[..scala_library].iter().cloned().chain(cp).collect();
        let java_classes = javac::compile(&java, &out, &classpath).unwrap_or_else(|e| fail(&e));
        timings.add(Stage::Javac, start);
        if !java_classes.is_empty() {
            let start = Started::now();
            entries.extend(java_classes.iter().map(|(name, bytes)| (name.clone(), &bytes[..])));
            output::write(&out, &entries, (main_class.as_deref(), threads)).unwrap_or_else(|e| fail(&e));
            timings.add(Stage::Writing, start);
        }
    }
    if print_timings {
        timings.lines(begun.elapsed()).iter().for_each(|line| eprintln!("{line}"));
    }
    let run = problems::Refused { refused: &refused, typings, leave_out_refused };
    problems::report(&run, fatal, (&warnings, &sources));
}

/// The outcome of a unit refused as a whole for `refusal`.
fn refused_whole(refusal: Refusal) -> Isolated<Vec<ClassBytes>> {
    let refused = vec![FileRefusal { file: String::new(), refusal, typing: 1 }];
    let timings = Timings::default();
    Isolated { out: Vec::new(), diags: Diagnostics::default(), refused, typings: 1, timings }
}
