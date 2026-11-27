use clap::Parser;
use jsgen::Output;
use jsgen::link::{self, Mode, ModuleKind};
use lower::{Isolated, Options};
use std::path::{Path, PathBuf};
use syntax::diag::{Diagnostics, Level};
use syntax::source::{SourceFile, Sources};
use tasty::Universe;

/// dotty's error ending a run with warnings under `-Werror` (`Reporter.printSummary`).
const WERROR: &str = "No warnings can be incurred under -Werror";

/// Compiles Scala files through the Rust frontend for Scala.js: a Scala.js IR file (`.sjsir`), a
/// JVM class file and the TASTy of each class, as dotty `-scalajs` does. The files are typed as one
/// unit, with the options of their `//> using options` directives. When the frontend refuses a
/// file, the refused files are reported, nothing is written (but with `--leave-out-refused`) and
/// the run fails. Warnings are printed after the refusals; under `-Werror` or a `-Wconf` rule
/// making them errors they fail the run as well, refused where `-Wconf` rules are given. With
/// `--link`, the files are then linked with the bundled `scala-js-ld` into `main.js` beside them.
///
/// Environment: SCIVOLO_LIBS holds the library jars (default: the distribution's, else the
/// Coursier cache).
#[derive(Parser)]
#[command(name = "scivolo-js", version = version::VERSION)]
struct Cli {
    /// A jar or directory of TASTy and Java class files the sources see; `--link` links its
    /// Scala.js IR with them.
    #[arg(long)]
    cp: Vec<PathBuf>,
    /// The directory to write the files to.
    #[arg(short)]
    d: PathBuf,
    /// Links the program into `<d>/main.js`, optimized (`fast`) or also minified (`full`).
    #[arg(long)]
    link: Option<Mode>,
    /// The kind of module `--link` writes (an ES module to `<d>/main.mjs`).
    #[arg(long, alias = "moduleKind", default_value = "NoModule")]
    module_kind: ModuleKind,
    /// The class whose `main` method the linked program runs (default: the one there is; a module
    /// needs none).
    #[arg(long)]
    main_class: Option<String>,
    /// A compiler option of all sources, checked as the options of their directives.
    #[arg(long = "scalac-option", allow_hyphen_values = true)]
    scalac_options: Vec<String>,
    /// Writes the files of the sources the frontend accepts, leaving out the refused ones and the
    /// files that need them, then fails; for tests and measurements only.
    #[arg(long)]
    leave_out_refused: bool,
    /// The Scala files.
    #[arg(required = true)]
    files: Vec<String>,
}

fn main() {
    let Cli {
        cp,
        d: out,
        link,
        module_kind,
        main_class,
        scalac_options: mut options,
        leave_out_refused,
        files,
    } = Cli::parse();
    let library = library_jars().unwrap_or_else(|e| fail(&e));
    let jars = [&library[..], &cp].concat();
    let on_the_jvm: Vec<usize> =
        [0, library.len() - 2].into_iter().chain(library.len()..jars.len()).collect();
    let mut open = || {
        let mut u = Universe::open(&jars).unwrap_or_else(|e| fail(&format!("opening the library: {e:?}")));
        u.set_jdk(classfile::Jdk::default());
        u.scala_js = true;
        u.use_java_classfiles(&on_the_jvm)
            .unwrap_or_else(|e| fail(&format!("reading the class files of {jars:?}: {e}")));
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
    let wconf = options.iter().any(|o| o.starts_with(lower::WCONF));
    let Options { config, fatal, wconf_warning, .. } = Options::checked(&options)
        .unwrap_or_else(|o| fail(&format!("the typer does not support option `{o}`")));
    let nowarn = config.warnings.nowarn;
    let backend = (lower::Backend::Js, jsgen::unit);
    let message = |e: &lower::Refusal| e.what.replace("\n  ", " ");
    let Isolated { out: files, refused, diags, .. } =
        lower::compile_isolated(&mut open, &sources, config, None, backend)
            .unwrap_or_else(|e| fail(&message(&e)));
    for r in &refused {
        eprintln!("{}: {}", r.file, message(&r.refusal));
    }
    let warned = !nowarn && warn(&sources, lower::with_wconf_warning(diags, wconf_warning));
    let fatal = (fatal && warned).then_some(if wconf { lower::UNSUPPORTED_FATAL_WARNINGS } else { WERROR });
    if let Some(message) = fatal {
        eprintln!("{message}");
    }
    let failed = !refused.is_empty() || fatal.is_some();
    if !failed || leave_out_refused {
        write(&out, &files);
    }
    if failed {
        std::process::exit(1);
    }

    if let Some(mode) = link {
        let main = link::main_class(&files, main_class.as_deref(), module_kind).unwrap_or_else(|e| fail(&e));
        link::link(&out, &cp, main.as_deref(), mode, module_kind).unwrap_or_else(|e| fail(&e));
    }
}

/// The jars the sources are typed against, Scala's standard library first: Scala's library and
/// the JDK, through javalib's TASTy and the JDK's declarations, with the Scala Native libraries
/// javalib's TASTy refers to, then `scalajs-library`, read from its class files, and last Scala's
/// library built for Scala.js, for the TASTy of its Scala.js classes (`js.internal.UnitOps`).
fn library_jars() -> Result<Vec<PathBuf>, String> {
    let mut out = vec![libs::scala_library()?];
    for lib in ["nativelib", "clib", "posixlib"] {
        out.push(libs::jar(lib)?);
    }
    out.extend([libs::JAVALIB_TASTY_JAR, libs::JDK_DECLARATIONS_JAR].map(libs::checked_in));
    out.extend(libs::scala_js_jars()?.into_iter().skip(1));
    Ok(out)
}

/// Prints the warnings of `diags` on `sources`, each `warning: FILE:LINE:COLUMN: message`, and
/// tells whether there is one.
fn warn(sources: &[SourceFile], diags: Diagnostics) -> bool {
    let sources = Sources::new(sources).unwrap_or_else(|e| fail(&e));
    let warnings: Vec<_> = diags.items.iter().filter(|d| d.level == Level::Warning).collect();
    for d in &warnings {
        let at = d.offset.map_or_else(String::new, |o| format!("{}: ", lower::position(&sources, o)));
        eprintln!("warning: {at}{}", d.message);
    }
    !warnings.is_empty()
}

/// Writes each of `files` under directory `out`.
fn write(out: &Path, files: &[Output]) {
    for f in files {
        let path = out.join(&f.path);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).unwrap_or_else(|e| fail(&format!("creating {dir:?}: {e}")));
        }
        std::fs::write(&path, &f.bytes).unwrap_or_else(|e| fail(&format!("writing {path:?}: {e}")));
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
