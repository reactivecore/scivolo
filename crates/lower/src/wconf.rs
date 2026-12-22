// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/WConf.scala
//! The `-Wconf` rules of a run and the filters of `@nowarn`, parsed and matched as dotty does.

use regex_lite::Regex;
use syntax::diag::{Category, Diagnostic, ErrorMessageId};

/// The option prefix of `-Wconf` rules.
pub const WCONF: &str = "-Wconf:";

/// What a rule does to the warnings it matches (dotty's `Action` but `Default`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Error,
    Warning,
    /// A warning with the filters that match it; shown as a warning.
    Verbose,
    Info,
    Silent,
}

/// A filter of a rule or of `@nowarn` (dotty's `MessageFilter`).
#[derive(Clone, Debug)]
pub enum Filter {
    Any,
    Category(Category),
    Id(u16),
    /// The name of a message id, `TypeMismatch` for `E007`.
    Name(String),
    Message(Regex),
    Source(Regex),
    Origin(Regex),
    /// Matches no warning: the filter of a `@nowarn` whose argument does not parse.
    None,
}

impl Filter {
    /// Determines whether warning `d`, in the file at `path`, matches the filter.
    pub fn matches(&self, d: &Diagnostic, path: &str) -> bool {
        match self {
            Filter::Any => true,
            Filter::Category(c) => d.category == Some(*c),
            Filter::Id(n) => d.id.is_some_and(|id| id.code.number() == *n),
            Filter::Name(name) => d.id.is_some_and(|id| format!("{:?}", id.code) == *name),
            Filter::Message(r) => r.is_match(&d.message),
            Filter::Source(r) => r.is_match(path),
            Filter::Origin(r) => d.origin.as_ref().is_some_and(|o| r.is_match(o)),
            Filter::None => false,
        }
    }
}

/// The rules of all `-Wconf` options, the last one first.
#[derive(Debug, Default)]
pub struct WConf {
    rules: Vec<(Vec<Filter>, Action)>,
}

impl WConf {
    /// Collects the rules of all `-Wconf` options among `options`, or the warning dotty reports
    /// where one of them does not parse, its rules then ignored (dotty's `WConf.fromSettings` and
    /// `WConf.parsed`). A rule is `FILTER&...&FILTER:ACTION`, rules separated by commas.
    pub fn parsed(options: &[&str]) -> Result<WConf, String> {
        let values = options.iter().filter_map(|o| o.strip_prefix(WCONF));
        let given: Vec<&str> = values.flat_map(|r| java_split(r, ',')).collect();
        let (mut rules, mut errors) = (Vec::new(), Vec::new());
        for rule in given.iter().rev() {
            match parse_rule(rule) {
                Ok(rule) => rules.push(rule),
                Err(e) => errors.extend(e),
            }
        }
        if errors.is_empty() {
            return Ok(WConf { rules });
        }
        let multi = match given.len() > 1 {
            true => {
                "\nNote: for multiple filters, use `-Wconf:filter1:action1,filter2:action2`\n      or alternatively          `-Wconf:filter1:action1 -Wconf:filter2:action2`"
            }
            false => "",
        };
        Err(format!(
            "Failed to parse `-Wconf` configuration: {}\n{}{multi}",
            given.join(","),
            errors.join("\n")
        ))
    }

    /// Determines the action of the last rule warning `d` in the file at `path` matches, if one
    /// does (dotty's `WConf.action`).
    pub fn action(&self, d: &Diagnostic, path: &str) -> Option<Action> {
        let matching = self.rules.iter().find(|(filters, _)| filters.iter().all(|f| f.matches(d, path)));
        matching.map(|&(_, action)| action)
    }
}

/// The rule `rule`, or why it does not parse.
fn parse_rule(rule: &str) -> Result<(Vec<Filter>, Action), Vec<String>> {
    let [filters, action] = java_split(rule, ':')[..] else {
        return Err(vec!["exactly one `:` expected (<filter>&...&<filter>:<action>)".into()]);
    };
    let filters = parse_filters(filters)?;
    let action = match action {
        "error" | "e" => Action::Error,
        "warning" | "w" => Action::Warning,
        "verbose" | "v" => Action::Verbose,
        "info" | "i" => Action::Info,
        "silent" | "s" => Action::Silent,
        _ => return Err(vec![format!("unknown action: `{action}`")]),
    };
    Ok((filters, action))
}

/// Parses the filters `filters`, joined by `&`, or tells why they do not parse (dotty's
/// `WConf.parseFilters`).
pub fn parse_filters(filters: &str) -> Result<Vec<Filter>, Vec<String>> {
    let (parsed, errors): (Vec<_>, Vec<_>) =
        java_split(filters, '&').into_iter().map(filter).partition(Result::is_ok);
    if !errors.is_empty() {
        return Err(errors.into_iter().filter_map(Result::err).collect());
    }
    match parsed.is_empty() {
        true => Err(vec!["no filters or no action defined".into()]),
        false => Ok(parsed.into_iter().filter_map(Result::ok).collect()),
    }
}

/// Parses `filter`; a message name is not checked, a regular expression the `regex-lite` crate
/// does not take is refused as one that does not parse.
fn filter(filter: &str) -> Result<Filter, String> {
    if filter == "any" {
        return Ok(Filter::Any);
    }
    let Some((key, conf)) = filter.split_once('=').filter(|(k, c)| !k.is_empty() && !c.is_empty()) else {
        return Err(format!("unknown filter: {filter}"));
    };
    let regex =
        |conf: &str| Regex::new(&unquoted(conf)).map_err(|e| format!("invalid pattern `{conf}`: {e}"));
    Ok(match key {
        "msg" => Filter::Message(regex(conf)?),
        "src" => Filter::Source(regex(conf)?),
        "origin" => Filter::Origin(regex(conf)?),
        "name" => Filter::Name(conf.to_owned()),
        "id" => Filter::Id(error_id(conf)?),
        "cat" => Filter::Category(match conf {
            "configuration" => Category::Configuration,
            "deprecation" => Category::Deprecation,
            "feature" => Category::Feature,
            "unchecked" => Category::Unchecked,
            _ => return Err(format!("unknown category: {conf}")),
        }),
        _ => return Err(format!("unknown filter: {key}")),
    })
}

/// Rewrites the quotes `\Q…\E` of Java pattern `pattern`, which `regex-lite` lacks, as escaped text.
fn unquoted(pattern: &str) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(at) = rest.find('\\') {
        let (before, escape) = rest.split_at(at);
        out.push_str(before);
        let Some(quoted) = escape.strip_prefix("\\Q") else {
            let len = escape.chars().nth(1).map_or(1, |c| 1 + c.len_utf8());
            out.push_str(&escape[..len]);
            rest = &escape[len..];
            continue;
        };
        let (text, after) = quoted.split_once("\\E").unwrap_or((quoted, ""));
        out.push_str(&regex_lite::escape(text));
        rest = after;
    }
    out + rest
}

/// The number of message id `conf`, `E` and digits or digits (dotty's `ErrorId`).
fn error_id(conf: &str) -> Result<u16, String> {
    let digits = conf.strip_prefix('E').unwrap_or(conf);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid error message id: {conf}"));
    }
    let n = digits.parse::<u16>().ok().filter(|&n| n <= ErrorMessageId::LAST);
    n.ok_or_else(|| format!("Unknown error message number: E{digits}"))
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
    use super::{Action, WConf};
    use syntax::diag::{Category, Diagnostics, ErrorMessageId, MessageId};

    fn actions(options: &[&str]) -> Result<Vec<Action>, String> {
        WConf::parsed(options).map(|w| w.rules.into_iter().map(|(_, a)| a).collect())
    }

    #[test]
    fn parses_rules_of_several_options() {
        let options = ["-Wconf:cat=deprecation:w,any:e", "-deprecation", "-Wconf:msg=a&src=b:s"];
        assert_eq!(actions(&options), Ok(vec![Action::Silent, Action::Error, Action::Warning]));
        assert_eq!(actions(&["-Wconf:id=E008:s,id=12:e"]), Ok(vec![Action::Error, Action::Silent]));
    }

    #[test]
    fn drops_empty_pieces_at_the_end_as_java_splits() {
        for o in ["-Wconf:any:e,", "-Wconf:any:e:", "-Wconf:any&:e"] {
            assert_eq!(actions(&[o]), Ok(vec![Action::Error]), "{o}");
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
        let err = |o| actions(&[o]).unwrap_err();
        assert!(err("-Wconf:a:b:c").ends_with("exactly one `:` expected (<filter>&...&<filter>:<action>)"));
        assert!(err("-Wconf:id=x8:s").ends_with("invalid error message id: x8"));
        assert!(err("-Wconf:id=E999:s").ends_with("Unknown error message number: E999"));
    }

    #[test]
    fn matches_the_last_rule_whose_filters_all_match() {
        let mut d = Diagnostics::default();
        let id =
            MessageId { code: ErrorMessageId::UncheckedTypePattern, kind: "Pattern Match", explained: true };
        d.warning(
            3,
            syntax::diag::Message {
                text: "the type test for List[Int] cannot be checked".into(),
                id: Some(id),
            },
        );
        d.items[0].category = Some(Category::Unchecked);
        let action = |o: &str, path| WConf::parsed(&[o]).unwrap().action(&d.items[0], path);
        assert_eq!(action("-Wconf:id=E092:s", "a"), Some(Action::Silent));
        assert_eq!(action("-Wconf:name=UncheckedTypePattern:i", "a"), Some(Action::Info));
        assert_eq!(action("-Wconf:cat=unchecked&msg=List\\[Int\\]:e", "a"), Some(Action::Error));
        assert_eq!(action("-Wconf:any:s,src=gen/.*:w", "/p/gen/a.scala"), Some(Action::Warning));
        assert_eq!(action("-Wconf:cat=deprecation:s,id=E129:s", "a"), None);
        assert_eq!(action("-Wconf:msg=\\Qtest for List[Int]\\E:s", "a"), Some(Action::Silent));
        assert_eq!(action("-Wconf:msg=\\Qcannot be\\E\\schecked:s", "a"), Some(Action::Silent));
        assert_eq!(action("-Wconf:msg=\\\\Qtest:s", "a"), None);
    }
}
