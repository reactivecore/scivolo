//! `scivolo-fetch`: resolves Maven coordinates and prints the paths of their files, as
//! `coursier fetch` does.

use std::process::ExitCode;

use clap::Parser;
use fetch::pom::{Coordinate, Module};
use fetch::repository::Repository;
use fetch::resolve::{Request, Root, resolve};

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
    /// Resolves against a repository: a `file://` URL or a directory; tried in order.
    #[arg(short = 'r', long = "repository", value_name = "URL", required = true)]
    repositories: Vec<String>,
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
    let repositories =
        args.repositories.iter().map(|r| Repository::parse(r)).collect::<Result<Vec<_>, _>>()?;
    let root = |text: &String, transitive| Ok(Root { coordinate: coordinate(text)?, transitive });
    let transitive = args.coordinates.iter().map(|c| root(c, true));
    let request = Request {
        roots: transitive
            .chain(args.intransitive.iter().map(|c| root(c, false)))
            .collect::<Result<_, String>>()?,
        exclusions: args.exclusions.iter().map(|e| exclusion(e)).collect::<Result<_, _>>()?,
    };
    for file in resolve(&repositories, &request)? {
        println!("{}", file.display());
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
