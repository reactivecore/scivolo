use clap::Parser;
use std::collections::BTreeMap;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use syntax::names::Names;
use tasty::Universe;
use typer::dump::library_jars;
use typer::tpd::Tpd;

/// Reads every TASTy file of a jar whole, as `-from-tasty` does, and counts the files read,
/// those refused and the member bodies refused, by reason.
///
/// Environment: SCIVOLO_LIBS holds the library jars (default: ref/libs).
#[derive(Parser)]
#[command(name = "scivolo-from-tasty")]
struct Cli {
    /// The jar whose TASTy files are read.
    jar: PathBuf,
    /// The jars it depends on, colon-separated.
    #[arg(long, default_value = "")]
    cp: String,
    /// Print one line per file: its path, `read` with its refused bodies, or why it is refused.
    #[arg(long)]
    list: bool,
}

/// What reading a file gave.
enum Outcome {
    /// The members whose bodies are refused, each with the reason.
    Read(Vec<(String, &'static str)>),
    Refused(String),
}

fn main() {
    let Cli { jar, cp, list } = Cli::parse();
    let libs = std::env::var_os("SCIVOLO_LIBS")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs"), PathBuf::from);
    let mut jars = library_jars(&libs);
    let index = jars.len();
    jars.push(jar);
    jars.extend(cp.split(':').filter(|j| !j.is_empty()).map(PathBuf::from));
    let open = || Universe::open(&jars).expect("opening the jars");
    let mut u = open();
    let mut outcomes = Vec::new();
    for path in u.tasty_paths(index) {
        let run = std::panic::catch_unwind(AssertUnwindSafe(|| read(&mut u, &path)));
        let outcome = run.unwrap_or_else(|e| {
            let text = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            Outcome::Refused(format!("panic: {}", text.unwrap_or_default().lines().next().unwrap_or("")))
        });
        if matches!(&outcome, Outcome::Refused(r) if r.starts_with("panic")) {
            u = open();
        }
        if list {
            match &outcome {
                Outcome::Read(stubs) => {
                    let stubs: Vec<String> = stubs.iter().map(|(m, r)| format!("{m}: {r}")).collect();
                    println!("{path}\tread\t{}", stubs.join("; "))
                }
                Outcome::Refused(r) => println!("{path}\trefused\t{r}"),
            }
        }
        outcomes.push(outcome);
    }
    summary(&outcomes);
}

/// Reads file `path` of the jar whole.
fn read(u: &mut Universe, path: &str) -> Outcome {
    let file = match u.load_file(path) {
        Ok(Some(file)) => file,
        Ok(None) => return Outcome::Refused("a file the library does not hold".into()),
        Err(e) => return Outcome::Refused(format!("unreadable: {e:?}")),
    };
    let (mut tpd, mut names) = (Tpd::default(), Names::default());
    match typer::unpickle::top_level(u, &mut tpd, &mut names, file) {
        Ok(read) => Outcome::Read(read.stubbed.iter().map(|s| (u.full_name(s.member), s.reason)).collect()),
        Err(reason) => Outcome::Refused(reason.to_owned()),
    }
}

/// Prints the files read and refused, and the refusals by reason, most frequent first.
fn summary(outcomes: &[Outcome]) {
    let mut refused: BTreeMap<&str, usize> = BTreeMap::new();
    let mut stubbed: BTreeMap<&str, usize> = BTreeMap::new();
    let mut read = 0;
    for o in outcomes {
        match o {
            Outcome::Read(stubs) => {
                read += 1;
                stubs.iter().for_each(|(_, r)| *stubbed.entry(r).or_default() += 1);
            }
            Outcome::Refused(r) => *refused.entry(r).or_default() += 1,
        }
    }
    let bodies: usize = stubbed.values().sum();
    println!(
        "files: {}  read: {read}  refused: {}  refused bodies in read files: {bodies}",
        outcomes.len(),
        outcomes.len() - read
    );
    for (title, counts) in [("refused files", refused), ("refused bodies", stubbed)] {
        let mut by_count: Vec<(&str, usize)> = counts.into_iter().collect();
        by_count.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        by_count.iter().for_each(|(r, n)| println!("{title}\t{n}\t{r}"));
    }
}
