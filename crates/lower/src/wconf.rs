// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/WConf.scala
//! The `-Wconf` rules of a run, parsed as dotty parses them.

use syntax::diag::Diagnostics;

/// The option prefix of `-Wconf` rules.
pub const WCONF: &str = "-Wconf:";

/// The categories a `cat=` filter names.
const CATEGORIES: [&str; 4] = ["configuration", "deprecation", "feature", "unchecked"];

/// The names of the action that turns a warning into an error.
const ERROR: [&str; 2] = ["error", "e"];

/// The names of the other actions.
const OTHER_ACTIONS: [&str; 8] = ["warning", "w", "verbose", "v", "info", "i", "silent", "s"];

/// Collects the actions of the rules of all `-Wconf` options among `options`, or the warning dotty
/// reports at the first warning where one of them does not parse, its rules then ignored (dotty's
/// `WConf.fromSettings` and `WConf.parsed`). A rule is `FILTER&...&FILTER:ACTION`, rules separated
/// by commas; the patterns of `msg=`, `src=` and `origin=` filters and whether the message an
/// `id=` or `name=` filter names exists are not checked.
pub fn actions<'a>(options: &[&'a str]) -> Result<Vec<&'a str>, String> {
    let values = options.iter().filter_map(|o| o.strip_prefix(WCONF));
    let rules: Vec<&str> = values.flat_map(|r| java_split(r, ',')).collect();
    let (mut actions, mut errors) = (Vec::new(), Vec::new());
    for rule in rules.iter().rev() {
        match parse(rule) {
            Ok(action) => actions.push(action),
            Err(e) => errors.extend(e),
        }
    }
    if errors.is_empty() {
        return Ok(actions);
    }
    let multi = match rules.len() > 1 {
        true => {
            "\nNote: for multiple filters, use `-Wconf:filter1:action1,filter2:action2`\n      or alternatively          `-Wconf:filter1:action1 -Wconf:filter2:action2`"
        }
        false => "",
    };
    Err(format!("Failed to parse `-Wconf` configuration: {}\n{}{multi}", rules.join(","), errors.join("\n")))
}

/// Determines the warnings of a run, `warnings`, after dotty's warning `wconf` about `-Wconf`
/// rules that do not parse, which it reports at the first warning.
pub fn with_wconf_warning(warnings: Diagnostics, wconf: Option<String>) -> Diagnostics {
    let Some(wconf) = wconf.filter(|_| !warnings.items.is_empty()) else { return warnings };
    let mut out = Diagnostics::default();
    out.warning_unpositioned(wconf);
    out.items.extend(warnings.items);
    out
}

/// Determines whether `action` turns a warning into an error.
pub fn is_error(action: &str) -> bool {
    ERROR.contains(&action)
}

/// The action of `rule`, or why it does not parse.
fn parse(rule: &str) -> Result<&str, Vec<String>> {
    let [filters, action] = java_split(rule, ':')[..] else {
        return Err(vec!["exactly one `:` expected (<filter>&...&<filter>:<action>)".into()]);
    };
    let filters = java_split(filters, '&');
    if filters.is_empty() {
        return Err(vec!["no filters or no action defined".into()]);
    }
    let errors: Vec<String> = filters.into_iter().filter_map(|f| filter(f).err()).collect();
    if !errors.is_empty() {
        return Err(errors);
    }
    match ERROR.contains(&action) || OTHER_ACTIONS.contains(&action) {
        true => Ok(action),
        false => Err(vec![format!("unknown action: `{action}`")]),
    }
}

/// Checks `filter`.
fn filter(filter: &str) -> Result<(), String> {
    if filter == "any" {
        return Ok(());
    }
    match filter.split_once('=') {
        Some((key, conf)) if !key.is_empty() && !conf.is_empty() => match key {
            "msg" | "name" | "src" | "origin" => Ok(()),
            "id" if is_error_id(conf) => Ok(()),
            "id" => Err(format!("invalid error message id: {conf}")),
            "cat" if CATEGORIES.contains(&conf) => Ok(()),
            "cat" => Err(format!("unknown category: {conf}")),
            _ => Err(format!("unknown filter: {key}")),
        },
        _ => Err(format!("unknown filter: {filter}")),
    }
}

/// Whether `conf` has the form of an error message number, `E` and digits or digits (dotty's
/// `ErrorId`).
fn is_error_id(conf: &str) -> bool {
    let digits = conf.strip_prefix('E').unwrap_or(conf);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Splits `s` at `sep` as Java's `String.split` does: where `sep` occurs, without the empty
/// pieces at the end.
fn java_split(s: &str, sep: char) -> Vec<&str> {
    let mut pieces: Vec<&str> = s.split(sep).collect();
    if pieces.len() > 1 {
        while pieces.last() == Some(&"") {
            pieces.pop();
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::{actions, is_error};

    #[test]
    fn parses_rules_of_several_options() {
        let options = ["-Wconf:cat=deprecation:w,any:e", "-deprecation", "-Wconf:msg=a&src=b:s"];
        assert_eq!(actions(&options), Ok(vec!["s", "e", "w"]));
        assert!(actions(&options).unwrap().iter().any(|a| is_error(a)));
        assert_eq!(actions(&["-Wconf:id=E008:s,id=12:e"]), Ok(vec!["e", "s"]));
    }

    #[test]
    fn drops_empty_pieces_at_the_end_as_java_splits() {
        for o in ["-Wconf:any:e,", "-Wconf:any:e:", "-Wconf:any&:e"] {
            assert_eq!(actions(&[o]), Ok(vec!["e"]), "{o}");
        }
        assert!(actions(&["-Wconf:&:e"]).unwrap_err().ends_with("no filters or no action defined"));
    }

    #[test]
    fn reports_rules_dotty_does_not_parse() {
        let warning = actions(&["-Wconf:cat=deprecation:w,cat=scaladoc:ws,any:e"]).unwrap_err();
        assert!(warning.starts_with(
            "Failed to parse `-Wconf` configuration: cat=deprecation:w,cat=scaladoc:ws,any:e\nunknown category: scaladoc\nNote:"
        ));
        assert_eq!(
            actions(&["-Wconf:any:x"]),
            Err("Failed to parse `-Wconf` configuration: any:x\nunknown action: `x`".into())
        );
        assert!(
            actions(&["-Wconf:a:b:c"])
                .unwrap_err()
                .ends_with("exactly one `:` expected (<filter>&...&<filter>:<action>)")
        );
        assert!(actions(&["-Wconf:id=x8:s"]).unwrap_err().ends_with("invalid error message id: x8"));
    }
}
