use std::path::{Path, PathBuf};

/// Dotty's options that ask for SemanticDB files (`-Xsemanticdb` and its alias).
const ENABLE: [&str; 2] = ["-Xsemanticdb", "-Ysemanticdb"];

/// Dotty's option that puts the source text into the SemanticDB files.
const TEXT: &str = "-semanticdb-text";

/// Dotty's option for the directory of the SemanticDB files, followed by it or a colon and it.
const TARGET: &str = "-semanticdb-target";

/// Dotty's option for the directory source paths are relative to, followed by it or a colon and it.
pub const SOURCEROOT: &str = "-sourceroot";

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
    /// Refuses `-semanticdb-target` or `-sourceroot` without a directory, and a `-sourceroot`
    /// other than the working directory, which the TASTy of the sources names them relative to;
    /// by the option.
    pub fn extract<'a>(options: &[&'a str]) -> Result<(Option<Settings>, Vec<&'a str>), String> {
        let (mut enabled, mut text, mut target, mut sourceroot) = (false, false, None, PathBuf::from("."));
        let (mut rest, mut args) = (Vec::new(), options.iter().copied());
        while let Some(arg) = args.next() {
            let (name, colon_value) = arg.split_once(':').map_or((arg, None), |(n, v)| (n, Some(v)));
            let mut value =
                || colon_value.or_else(|| args.next()).filter(|v| !v.is_empty()).ok_or(arg.to_owned());
            match name {
                _ if ENABLE.contains(&arg) => enabled = true,
                TEXT if colon_value.is_none() => text = true,
                TARGET => target = Some(PathBuf::from(value()?)),
                SOURCEROOT => {
                    sourceroot = PathBuf::from(value()?);
                    if !is_working_directory(&sourceroot) {
                        return Err(format!("{SOURCEROOT} {}", sourceroot.display()));
                    }
                }
                _ => rest.push(arg),
            }
        }
        Ok((enabled.then_some(Settings { target, text, sourceroot }), rest))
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
}
