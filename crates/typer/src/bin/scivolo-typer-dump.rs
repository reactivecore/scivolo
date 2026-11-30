use clap::Parser;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::{JAVALIB_TASTY_JAR, dump, jvm_jars, library_jars};

/// Prints what the typer makes of Scala files, in the format of `scripts/typer-oracle`.
///
/// Environment: SCIVOLO_LIBS holds the library jars (default: ref/libs).
#[derive(Parser)]
#[command(name = "scivolo-typer-dump")]
struct Cli {
    /// The files, one `path<TAB>options` per line.
    #[arg(long, value_name = "LIST")]
    list: PathBuf,
    /// Print type errors even when the unit also hits an unsupported construct.
    #[arg(long)]
    errors_first: bool,
    /// Expand inline calls and print only the outermost `Inlined` trees.
    #[arg(long)]
    inlined: bool,
    /// Type against the jars and the JDK as the JVM backend does: without Scala Native's
    /// libraries, classes and members javalib lacks read from the JDK's class files, Java classes
    /// from those of the Scala library and `-classpath`. A file whose `-classpath` names javalib's
    /// TASTy jar is typed against javalib and Scala Native's libraries alone.
    #[arg(long)]
    jvm: bool,
}

fn main() {
    let Cli { list, errors_first, inlined, jvm } = Cli::parse();
    let libs = std::env::var_os("SCIVOLO_LIBS")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs"), PathBuf::from);
    let (native_jars, jvm_jars) = (library_jars(&libs), jvm_jars(&libs));
    let jobs = std::fs::read_to_string(list).expect("reading the list");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in jobs.lines().filter(|l| !l.is_empty()) {
        let (path, options) = line.split_once('\t').unwrap_or((line, ""));
        let options: Vec<&str> = options.split(' ').filter(|o| !o.is_empty()).collect();
        let mut b = format!("== file {path}\n");
        let classpath = options.windows(2).filter(|w| w[0] == "-classpath").flat_map(|w| w[1].split(':'));
        let classpath: Vec<PathBuf> = classpath.map(PathBuf::from).collect();
        let on_jdk = jvm && !classpath.iter().any(|j| j.ends_with(JAVALIB_TASTY_JAR));
        let mut jars = if on_jdk { jvm_jars.clone() } else { native_jars.clone() };
        let library = jars.len();
        jars.extend(classpath);
        let run = std::panic::catch_unwind(|| {
            let mut u = Universe::open(&jars).expect("opening the library");
            if on_jdk {
                let on_the_jvm: Vec<usize> = std::iter::once(0).chain(library..jars.len()).collect();
                u.set_jdk(classfile::Jdk::default());
                u.set_jvm_target();
                u.use_java_classfiles(&on_the_jvm).expect("reading the class files");
            }
            let text = std::fs::read(path).expect("reading the source");
            dump(
                &mut u,
                &SourceFile::new(path, String::from_utf8_lossy(&text)),
                &options,
                errors_first,
                inlined,
            )
        });
        match run {
            Ok(text) => b.push_str(&text),
            Err(e) => {
                let msg = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                writeln!(b, "== crash {}", msg.unwrap_or_default().replace('\n', " ")).unwrap();
            }
        }
        out.write_all(b.as_bytes()).unwrap();
        out.flush().unwrap();
    }
}
