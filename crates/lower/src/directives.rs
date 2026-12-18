//! The header of a script source: a `#!` header and the `//> using` directives before the code.

/// The keys of the `//> using` directive for compiler options.
const OPTIONS: [&str; 6] =
    ["option", "options", "scalacOption", "scalacOptions", "scalac-option", "scalac-options"];

/// The keys of the `//> using` directive for dependencies.
const DEPENDENCIES: [&str; 6] = ["dep", "deps", "dependency", "dependencies", "lib", "libs"];

/// The keys of the `//> using` directive for the Maven repositories dependencies come from.
const REPOSITORIES: [&str; 2] = ["repository", "repositories"];

/// The key of the `//> using` directive for options of the linker of native executables.
const LINKING: &str = "nativeLinking";

/// The key of the `//> using` directive for the build mode of native executables.
pub const MODE: &str = "nativeMode";

/// The length of the `#!` header of `text`, 0 without one: its first line, up to the first line
/// starting with `!#` if there is one (dotty's `ScriptSourceFile`, as scala-cli skips it).
fn shebang_len(text: &str) -> usize {
    if !text.starts_with("#!") {
        return 0;
    }
    let line_end = |from: usize| text[from..].find(['\r', '\n']).map_or(text.len(), |n| from + n);
    line_end(text.find("\n!#").map_or(0, |n| n + 1))
}

/// The lines before the code of `text`: a `#!` header, blank lines and comments.
fn header(text: &str) -> impl Iterator<Item = &str> {
    let mut in_block = false;
    text[shebang_len(text)..].lines().map_while(move |line| {
        let l = line.trim();
        if in_block {
            in_block = !l.contains("*/");
            return Some(line);
        }
        if let Some(rest) = l.strip_prefix("/*") {
            in_block = !rest.contains("*/");
            return Some(line);
        }
        (l.is_empty() || l.starts_with("//")).then_some(line)
    })
}

/// The words of a directive: a quoted one may hold blanks, a comma may end one.
fn words(line: &str) -> Vec<&str> {
    let (mut words, mut rest) = (Vec::new(), line.trim_start());
    while !rest.is_empty() {
        let (word, after) = match rest.strip_prefix('"').and_then(|r| r.split_once('"')) {
            Some(quoted) => quoted,
            None => rest.split_once(char::is_whitespace).unwrap_or((rest, "")),
        };
        words.push(word.trim_end_matches(','));
        rest = after.trim_start_matches(',').trim_start();
    }
    words
}

/// What the `//> using` directives of a source say.
#[derive(Debug, Default, PartialEq)]
pub struct Directives<'t> {
    pub options: Vec<&'t str>,
    /// The dependencies, each with the key naming it.
    pub deps: Vec<(&'t str, &'t str)>,
    /// The repositories the dependencies come from, besides the default ones.
    pub repositories: Vec<&'t str>,
    /// The options for the linker of a native executable, used by `scivolo-aot` only.
    pub linking: Vec<&'t str>,
    /// The build mode of a native executable, such as `release-fast`, used by `scivolo-aot` only.
    pub mode: Option<&'t str>,
}

/// Reads the `//> using` directives of `text`, or the first directive the frontend does not
/// honour: any but options, dependencies, repositories, `nativeLinking`, one `nativeMode` value
/// and `scala` with version `scala`, 3.9 or 3.
pub fn directives<'t>(text: &'t str, scala: &str) -> Result<Directives<'t>, String> {
    let mut found = Directives::default();
    for line in header(text) {
        let Some(rest) = line.trim_start().strip_prefix("//> using") else { continue };
        let words = words(rest);
        let (key, values) = words.split_first().map_or(("", &[][..]), |(k, v)| (*k, v));
        match key {
            "scala" if matches!(*values, [v] if v == "3" || v == "3.9" || v == scala) => {}
            "scala" => return Err(format!("`//> using scala {}`", values.join(" "))),
            LINKING => found.linking.extend(values),
            MODE => match (values, found.mode) {
                ([v], None) => found.mode = Some(v),
                ([v], Some(m)) if *v == m => {}
                _ => return Err(format!("`//> using {MODE} {}`", values.join(" "))),
            },
            k if OPTIONS.contains(&k) => found.options.extend(values),
            k if DEPENDENCIES.contains(&k) => found.deps.extend(values.iter().map(|&v| (key, v))),
            k if REPOSITORIES.contains(&k) => found.repositories.extend(values),
            _ => return Err(format!("`//> using {key}`")),
        }
    }
    Ok(found)
}

/// `text` with its `#!` header blanked, lines and offsets kept.
pub fn without_header(text: &str) -> String {
    let (header, code) = text.split_at(shebang_len(text));
    let blank = |b: u8| if matches!(b, b'\r' | b'\n') { char::from(b) } else { ' ' };
    header.bytes().map(blank).collect::<String>() + code
}

#[cfg(test)]
mod tests {
    use super::{Directives, directives, without_header};
    use libimage::SCALA;

    fn deps(text: &str) -> Vec<&str> {
        directives(text, SCALA).unwrap().deps.into_iter().map(|(_, d)| d).collect()
    }

    #[test]
    fn directives_are_read_before_the_code_only() {
        let text = "#!/usr/bin/env scivolo\n\n// c\n//> using dep x\nobject A\n//> using dep y\n";
        assert_eq!(deps(text), ["x"]);
        let text = "/*\n  License text\n*/\n/* c */\n//> using dep z\n@main def m() = ()\n";
        assert_eq!(deps(text), ["z"]);
        assert!(deps("object A\n//> using dep y\n").is_empty());
    }

    #[test]
    fn accepts_the_scala_version_options_and_dependency_directives() {
        let none = Directives::default();
        let ok = "//> using scala 3.9.0\n//> using scala 3.9\n//> using scala 3\n// using dep x\n";
        assert_eq!(directives(ok, SCALA), Ok(none));
        let options = "//> using options -Werror \"-Wnonunit-statement\"\n//> using option -nowarn\n";
        assert_eq!(
            directives(options, SCALA).unwrap().options,
            ["-Werror", "-Wnonunit-statement", "-nowarn"]
        );
        for bad in ["scala 3.8.3", "scala 3.3", "scala 2.13", "scala 3.9.0 2.13.16"] {
            let text = format!("//> using {bad}");
            assert_eq!(directives(&text, SCALA), Err(format!("`{text}`")));
        }
        let dep = "  //> using dep com.lihaoyi::os-lib:0.11.4";
        let one = vec![("dep", "com.lihaoyi::os-lib:0.11.4")];
        assert_eq!(directives(dep, SCALA), Ok(Directives { deps: one, ..Directives::default() }));
        let repos = "//> using repository https://repo.example.com/maven\n//> using repositories central, r2";
        assert_eq!(
            directives(repos, SCALA).unwrap().repositories,
            ["https://repo.example.com/maven", "central", "r2"]
        );
        assert_eq!(deps("//> using deps a::b:1 \"c::d:2\""), ["a::b:1", "c::d:2"]);
        assert_eq!(
            deps("//> using lib a::b:1\n//> using libs c::d:2, e::f:3"),
            ["a::b:1", "c::d:2", "e::f:3"]
        );
        let quoted = "//> using options \"-Wconf:msg=a b:s\", -nowarn";
        assert_eq!(directives(quoted, SCALA).unwrap().options, ["-Wconf:msg=a b:s", "-nowarn"]);
    }

    #[test]
    fn reads_the_options_of_the_native_linker() {
        let text = "//> using nativeLinking -L/opt/pq/lib \"-L/my libs\"\n//> using nativeLinking -lssl\n";
        let linking = vec!["-L/opt/pq/lib", "-L/my libs", "-lssl"];
        assert_eq!(directives(text, SCALA), Ok(Directives { linking, ..Directives::default() }));
    }

    #[test]
    fn reads_one_native_mode() {
        let text = "//> using nativeMode \"release-fast\"\n//> using nativeMode release-fast\n";
        assert_eq!(directives(text, SCALA).unwrap().mode, Some("release-fast"));
        for bad in ["nativeMode debug\n//> using nativeMode release-full", "nativeMode", "nativeMode a b"] {
            assert!(directives(&format!("//> using {bad}\n"), SCALA).is_err(), "{bad}");
        }
    }

    #[test]
    fn refuses_other_directives_by_name() {
        let keys = [
            "file",
            "files",
            "jar",
            "jars",
            "resourceDir",
            "jvm",
            "javaOpt",
            "javaProp",
            "platform",
            "toolkit",
            "mainClass",
            "objectWrapper",
            "exclude",
            "plugin",
            "test.dep",
            "compileOnly.dep",
            "scalaSettings",
            "jsVersion",
            "packaging.output",
            "publish.name",
            "nonsense",
        ];
        for key in keys {
            let found = directives(&format!("//> using {key} x\n"), SCALA).map(drop);
            assert_eq!(found, Err(format!("`//> using {key}`")));
        }
        assert!(directives("//> using\n", SCALA).is_err());
    }

    #[test]
    fn blanks_a_shebang_line() {
        assert_eq!(
            without_header("#!/usr/bin/env scivolo\nobject A"),
            format!("{}\nobject A", " ".repeat(22))
        );
        assert_eq!(without_header("object A"), "object A");
        assert_eq!(without_header("#!/bin/sh\nexec x\n!#\nobject A"), "         \n      \n  \nobject A");
        assert_eq!(deps("#!/bin/sh\nexec x\n!#\n//> using dep x\n"), ["x"]);
    }
}
