//! `scivolo-fetch`: resolves Maven coordinates and prints the paths of their files, as
//! `coursier fetch` does.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use fetch::pom::{Coordinate, Module};
use fetch::repository::{Cache, default_specs, is_remote, load_credentials, parse_all, parse_credentials};
use fetch::resolve::{Artifacts, Request, Root, resolve};

/// Resolves Maven coordinates with their dependencies and prints their files, one per line.
#[derive(Parser)]
#[command(name = "scivolo-fetch", version)]
struct Args {
    /// The modules to resolve, as `group:artifact:version`.
    #[arg(value_name = "COORDINATE", required_unless_present = "intransitive")]
    coordinates: Vec<String>,
    /// Resolves a module without its dependencies, as `group:artifact:version`.
    #[arg(long, value_name = "COORDINATE")]
    intransitive: Vec<String>,
    /// Leaves out a module and what it depends on, as `group:artifact`; `*` stands for any.
    #[arg(long = "exclude", value_name = "GROUP:ARTIFACT")]
    exclusions: Vec<String>,
    /// Resolves against a repository too, after the default ones: an `http(s)://` URL, which may
    /// hold `user:password@`, a `file://` URL, a directory, `central` or `m2Local`; tried in
    /// order.
    #[arg(short = 'r', long = "repository", value_name = "URL")]
    repositories: Vec<String>,
    /// Leaves out the default repositories: those `$SCIVOLO_FETCH_REPOSITORIES` lists, else Maven
    /// Central.
    #[arg(long)]
    no_default: bool,
    /// Sends credentials to a host, as `host(realm) user:password`, the realm optional; after
    /// those of `$SCIVOLO_FETCH_CREDENTIALS` or the credentials file `credentials.properties` in
    /// scivolo's configuration directory.
    #[arg(long = "credentials", value_name = "CREDENTIALS")]
    credentials: Vec<String>,
    /// Keeps downloaded files in DIR [default: `$SCIVOLO_MAVEN_CACHE`, else `maven` in scivolo's
    /// cache directory].
    #[arg(long, value_name = "DIR")]
    cache: Option<PathBuf>,
    /// Uses only files already in the cache.
    #[arg(long)]
    offline: bool,
    /// Lists the `-sources.jar` of each module too, where the repository has one.
    #[arg(long)]
    sources: bool,
    /// Lists each module's own files [default: true, false with --sources].
    #[arg(long, value_name = "BOOL", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    default: Option<bool>,
    /// Prints the files on one line, separated as a Java class path.
    #[arg(long)]
    classpath: bool,
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("scivolo-fetch: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Resolves what `args` ask, the intransitive roots after the others, and prints the files.
fn run(args: Args) -> Result<(), String> {
    let defaults = if args.no_default { Vec::new() } else { default_specs() };
    let mut credentials = Vec::new();
    if defaults.iter().chain(&args.repositories).any(|s| is_remote(s)) {
        credentials.extend(load_credentials()?);
        for c in &args.credentials {
            credentials.extend(parse_credentials(c, "--credentials")?);
        }
    }
    let repositories = parse_all(&defaults, &args.repositories, &credentials)?;
    if repositories.is_empty() {
        return Err("no repository: --no-default needs -r".into());
    }
    let cache = Cache::locate(args.cache, args.offline);
    let root = |text: &String, transitive| Ok(Root { coordinate: coordinate(text)?, transitive });
    let transitive = args.coordinates.iter().map(|c| root(c, true));
    let request = Request {
        roots: transitive
            .chain(args.intransitive.iter().map(|c| root(c, false)))
            .collect::<Result<_, String>>()?,
        exclusions: args.exclusions.iter().map(|e| exclusion(e)).collect::<Result<_, _>>()?,
        artifacts: Artifacts { default: args.default.unwrap_or(!args.sources), sources: args.sources },
    };
    let files = resolve(&repositories, &cache, &request)?;
    if args.classpath {
        let joined = std::env::join_paths(&files).map_err(|e| e.to_string())?;
        println!("{}", joined.to_string_lossy());
    } else {
        files.iter().for_each(|f| println!("{}", f.display()));
    }
    Ok(())
}

/// Reads `group:artifact:version`.
fn coordinate(text: &str) -> Result<Coordinate, String> {
    match text.split(':').collect::<Vec<_>>()[..] {
        [g, a, v] if [g, a, v].iter().all(|p| !p.is_empty()) => {
            Ok(Coordinate { module: Module { group: g.into(), artifact: a.into() }, version: v.into() })
        }
        _ => Err(format!("{text}: expected group:artifact:version")),
    }
}

/// Reads `group:artifact`, either may be `*`.
fn exclusion(text: &str) -> Result<Module, String> {
    match text.split(':').collect::<Vec<_>>()[..] {
        [g, a] if !g.is_empty() && !a.is_empty() => Ok(Module { group: g.into(), artifact: a.into() }),
        _ => Err(format!("--exclude {text}: expected group:artifact")),
    }
}
