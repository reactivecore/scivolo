//! The compiler's arguments: options, their values, and arguments that are neither.

use crate::Options;
use std::borrow::Cow;

/// Dotty's options that take the next argument as their value (`-Wconf any:e`) and that the
/// frontend reads after a colon only.
const JOINED: [&str; 4] = ["-Wconf", "-Wshadow", "-Wunused", "-Xmacro-settings"];

/// An argument no option and no value is equal to.
const PROBE: &str = "\0";

/// Joins each option of `JOINED` among `options`, given with one hyphen or two, and its value in
/// the next argument by a colon (dotty's `doSet`).
pub fn with_joined_values<'a>(options: &[&'a str]) -> Vec<Cow<'a, str>> {
    let mut args = options.iter().copied().peekable();
    let mut joined = Vec::new();
    while let Some(arg) = args.next() {
        let name = arg.strip_prefix('-').filter(|o| o.starts_with('-')).unwrap_or(arg);
        let value = args.next_if(|v| JOINED.contains(&name) && !v.starts_with('-'));
        joined.push(value.map_or(Cow::Borrowed(arg), |v| Cow::Owned(format!("{name}:{v}"))));
    }
    joined
}

/// Reads the number of the last option among `options` named one of `names`, and lists the others; refuses
/// one without a number that `valid` accepts, which dotty rejects.
pub fn last_valued<'a, T: std::str::FromStr>(
    options: &[&'a str],
    names: &[&str],
    valid: impl Fn(&T) -> bool,
) -> Result<(Option<T>, Vec<&'a str>), String> {
    let (mut last, mut rest) = (None, Vec::new());
    let mut args = options.iter().copied();
    while let Some(arg) = args.next() {
        let (name, colon_value) = arg.split_once(':').map_or((arg, None), |(n, v)| (n, Some(v)));
        if !names.contains(&name) {
            rest.push(arg);
            continue;
        }
        let value = colon_value.or_else(|| args.next());
        let n = value.and_then(|v| v.parse::<T>().ok()).filter(&valid);
        let refused = || match colon_value {
            None => format!("{arg} {}", value.unwrap_or_default()),
            Some(_) => arg.to_owned(),
        };
        last = Some(n.ok_or_else(refused)?);
    }
    Ok((last, rest))
}

/// Leaves out of `options` the arguments that are neither an option nor the value of one, as
/// `Yimplicit-to-given`; keeps `@file`, which dotty replaces by the arguments in the file. The
/// arguments after the first option the frontend does not implement stay.
pub fn without_strays<'a>(options: &[&'a str]) -> Vec<&'a str> {
    let mut options = options.to_vec();
    while let Err(refused) = Options::checked(&options) {
        let stray = (0..options.len()).find(|&i| options[i] == refused && is_stray(&options, i));
        let Some(stray) = stray else { break };
        options.remove(stray);
    }
    options
}

/// Whether the first argument the frontend refuses among `options` is the one at `i`, neither an
/// option nor the value of one.
fn is_stray(options: &[&str], i: usize) -> bool {
    if options[i].starts_with(['-', '@']) {
        return false;
    }
    let mut probed = options.to_vec();
    probed[i] = PROBE;
    Options::checked(&probed).is_err_and(|refused| refused == PROBE)
}

#[cfg(test)]
mod tests {
    use super::{with_joined_values, without_strays};

    #[test]
    fn joins_values_as_dotty_reads_them() {
        let options = ["-Wconf", "any:e", "--Wunused", "all", "-Wshadow", "-Werror", "x"];
        assert_eq!(
            with_joined_values(&options),
            ["-Wconf:any:e", "-Wunused:all", "-Wshadow", "-Werror", "x"]
        );
    }

    #[test]
    fn leaves_out_strays_and_keeps_values() {
        let options = ["17", "-release", "17", "Yfoo", "-source", "future", "future", "-Wconf", "any:e"];
        let kept = ["-release", "17", "-source", "future", "-Wconf", "any:e"];
        assert_eq!(without_strays(&options), kept);
    }

    #[test]
    fn keeps_argument_files_and_options_not_implemented() {
        for kept in [&["@options.txt"][..], &["-Xprint:typer", "Yfoo"], &["-release", "x"]] {
            assert_eq!(without_strays(kept), kept);
        }
    }
}
