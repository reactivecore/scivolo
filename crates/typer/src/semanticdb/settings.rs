use std::path::{Path, PathBuf};

/// Dotty's options that ask for SemanticDB files (`-Xsemanticdb` and its alias).
const ENABLE: [&str; 2] = ["-Xsemanticdb", "-Ysemanticdb"];

/// Dotty's option that puts the source text into the SemanticDB files.
const TEXT: &str = "-semanticdb-text";

/// Dotty's option for the directory of the SemanticDB files, followed by it or a colon and it.
const TARGET: &str = "-semanticdb-target";

/// Dotty's option for the directory source paths are relative to, followed by it or a colon and it.
const SOURCEROOT: &str = "-sourceroot";

/// The SemanticDB files compiler options ask for.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The directory of the files' `META-INF/semanticdb`, if not the output directory.
    pub target: Option<PathBuf>,
    /// Whether the files hold the source text.
    pub text: bool,
    /// The directory the files name the sources relative to.
    pub sourceroot: PathBuf,
}

impl Settings {
    /// Splits the SemanticDB options and `-sourceroot` off `options`, the last of each counting:
    /// the settings if `-Xsemanticdb` or `-Ysemanticdb` is among them, and the other options.
    /// The flags may be followed by `:true` or `:false`, the directories by a colon and the
    /// directory or by the next option unless it starts with `-`, as dotty reads them.
    /// Refuses a flag with another value, `-semanticdb-target` or `-sourceroot` without a
    /// directory, and a `-sourceroot` other than the working directory, which the TASTy of the
    /// sources names them relative to; by the option.
    pub fn extract<'a>(options: &[&'a str]) -> Result<(Option<Settings>, Vec<&'a str>), String> {
        let (mut enabled, mut text, mut target, mut sourceroot) = (false, false, None, None);
        let (mut rest, mut args) = (Vec::new(), options.iter().copied().peekable());
        while let Some(arg) = args.next() {
            let (name, colon_value) = arg.split_once(':').map_or((arg, None), |(n, v)| (n, Some(v)));
            let flag = || flag_value(colon_value).ok_or(arg.to_owned());
            let mut value = || {
                let next = || args.next_if(|v| !v.starts_with('-'));
                colon_value.or_else(next).filter(|v| !v.is_empty()).ok_or(arg.to_owned())
            };
            match name {
                _ if ENABLE.contains(&name) => enabled = flag()?,
                TEXT => text = flag()?,
                TARGET => target = Some(PathBuf::from(value()?)),
                SOURCEROOT => sourceroot = Some(PathBuf::from(value()?)),
                _ => rest.push(arg),
            }
        }
        if let Some(root) = sourceroot.as_deref().filter(|r| !is_working_directory(r)) {
            return Err(format!("{SOURCEROOT} {}", root.display()));
        }
        let sourceroot = sourceroot.unwrap_or_else(|| PathBuf::from("."));
        Ok((enabled.then_some(Settings { target, text, sourceroot }), rest))
    }
}

/// Reads the value of a flag after its colon, if any: none or `true` sets it, `false` clears it,
/// in any case (dotty's `setBoolean`).
fn flag_value(colon_value: Option<&str>) -> Option<bool> {
    match colon_value.unwrap_or_default().to_ascii_lowercase().as_str() {
        "" | "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Whether directory `dir` is the working directory.
fn is_working_directory(dir: &Path) -> bool {
    let canonical = |d: &Path| std::fs::canonicalize(d).ok();
    canonical(dir).is_some_and(|d| Some(d) == canonical(Path::new(".")))
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use std::path::PathBuf;

    #[test]
    fn reads_the_semanticdb_options() {
        let options = ["-semanticdb-target:out", "-deprecation", "-sourceroot", "../typer", "-Ysemanticdb"];
        let (settings, rest) = Settings::extract(&options).unwrap();
        let target = Some(PathBuf::from("out"));
        assert_eq!(settings, Some(Settings { target, text: false, sourceroot: PathBuf::from("../typer") }));
        assert_eq!(rest, ["-deprecation"]);
        let (settings, rest) = Settings::extract(&["-semanticdb-text", "-sourceroot:."]).unwrap();
        assert_eq!((settings, rest.len()), (None, 0));
        let refused = |options: &[&str]| Settings::extract(options).err();
        assert_eq!(refused(&["-Xsemanticdb", "-semanticdb-target"]).as_deref(), Some("-semanticdb-target"));
        assert_eq!(refused(&["-sourceroot", ".."]).as_deref(), Some("-sourceroot .."));
    }

    #[test]
    fn reads_flag_values_and_no_option_as_a_directory() {
        let (settings, _) = Settings::extract(&["-Xsemanticdb:TRUE", "-semanticdb-text:true"]).unwrap();
        assert!(settings.is_some_and(|s| s.text));
        assert_eq!(Settings::extract(&["-Ysemanticdb", "-Xsemanticdb:false"]).unwrap().0, None);
        let refused = |options: &[&str]| Settings::extract(options).err();
        assert_eq!(refused(&["-semanticdb-text:yes"]).as_deref(), Some("-semanticdb-text:yes"));
        let target_then_option = ["-Xsemanticdb", "-semanticdb-target", "-deprecation"];
        assert_eq!(refused(&target_then_option).as_deref(), Some("-semanticdb-target"));
    }
}
