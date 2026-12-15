//! `scivolo-oracle classes DOTTY OURS`: compares two output directories' class files, one line
//! per file (`A.class: same`, `A.class: same by tasty-uuid`, `A.class: only in ours`) or per
//! difference (`A.class: method f()V: Code[3]: dotty 3: iload_1 ours 3: iload_2`); fails if a
//! file differs or one side lacks it.

use std::path::Path;
use std::process::ExitCode;

use oracle::classes::{Outcome, compare_dirs};

/// The most differences shown per file.
const SHOWN: usize = 20;

const USAGE: &str = "usage: scivolo-oracle classes DOTTY_DIR OUR_DIR";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [command, dotty, ours] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if command != "classes" {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let files = match compare_dirs(Path::new(dotty), Path::new(ours)) {
        Ok(files) => files,
        Err(e) => {
            eprintln!("scivolo-oracle: {e}");
            return ExitCode::from(2);
        }
    };

    let mut failed = false;
    for f in files {
        failed |= !matches!(f.outcome, Outcome::Same(_));
        print(&f.name, f.outcome);
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// Prints the outcome of file `name`.
fn print(name: &str, outcome: Outcome) {
    match outcome {
        Outcome::Same(rules) if rules.is_empty() => println!("{name}: same"),
        Outcome::Same(rules) => println!("{name}: same by {}", rules.join(", ")),
        Outcome::OnlyOurs => println!("{name}: only in ours"),
        Outcome::OnlyDotty => println!("{name}: only in dotty"),
        Outcome::Differs(differences) => {
            for d in differences.iter().take(SHOWN) {
                println!("{name}: {d}");
            }
            if differences.len() > SHOWN {
                println!("{name}: and {} more differences", differences.len() - SHOWN);
            }
        }
    }
}
