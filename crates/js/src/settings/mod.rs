// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSPositions.scala
//   compiler/src/dotty/tools/dotc/config/ScalaSettings.scala
//   compiler/src/dotty/tools/dotc/config/Settings.scala
//! The Scala.js settings of dotty (`-scalajs`, `-scalajs-*`) and the source URIs they give.

mod uri;

use std::sync::Arc;
use uri::Uri;

/// The option that compiles for Scala.js, which `scivolo-js` always does.
const SCALAJS: &str = "-scalajs";

/// The option that rebases the IR's source URIs.
const MAP_SOURCE_URI: &str = "-scalajs-mapSourceURI";

/// The option that gives objects nested in static objects static forwarders.
const NESTED_FORWARDERS: &str = "-scalajs-genStaticForwardersForNonTopLevelObjects";

/// The separator of the two URIs of a `-scalajs-mapSourceURI` value.
const MAP_ARROW: &str = "->";

/// What the Scala.js settings give the IR.
#[derive(Default)]
pub struct Settings {
    /// The URIs of `-scalajs-mapSourceURI`: a source under the first is named relative to it,
    /// resolved against the second if given.
    maps: Vec<(Uri, Option<Uri>)>,
    /// `-scalajs-genStaticForwardersForNonTopLevelObjects`.
    pub forwarders_for_nested_objects: bool,
    /// The URI the IR names each source file by, by its index in the unit.
    pub sources: Vec<Arc<str>>,
}

impl Settings {
    /// Reads the Scala.js settings among `options` as dotty does (`-opt:v` or `-opt v`, a
    /// comma-separated list of `uri1[->uri2]` for `-scalajs-mapSourceURI`, `true` or `false`
    /// for a flag) and returns them with the other options. Refuses, with dotty's error, a
    /// missing or bad value, a value of more than two URIs and a URI `java.net.URI` rejects.
    pub fn read<'a>(options: &[&'a str]) -> Result<(Settings, Vec<&'a str>), String> {
        let (mut settings, mut rest) = (Settings::default(), Vec::new());
        let mut args = options.iter().copied().peekable();
        while let Some(arg) = args.next() {
            let (name, value) = arg.split_once(':').map_or((arg, None), |(n, v)| (n, Some(v)));
            match name {
                SCALAJS | "--scalajs" => {
                    flag(name, value)?;
                }
                NESTED_FORWARDERS => settings.forwarders_for_nested_objects = flag(name, value)?,
                MAP_SOURCE_URI => {
                    let missing = || format!("missing argument for option {MAP_SOURCE_URI}");
                    let value =
                        value.or_else(|| args.next_if(|a| !a.starts_with('-'))).ok_or_else(missing)?;
                    for map in java_split(value, ",") {
                        settings.maps.push(source_uri_map(map)?);
                    }
                }
                _ => rest.push(arg),
            }
        }
        Ok((settings, rest))
    }

    /// Names each of `files`, the Scala sources by the paths given, by its URI in the IR.
    pub fn name_sources(&mut self, files: &[&String]) {
        self.sources = files.iter().map(|f| Arc::from(self.source_uri(f))).collect();
    }

    /// Determines the URI the IR names source file `path` by (dotty's `JSPositions`
    /// `toIRSource`): the file's `file:` URI against the working directory, rebased by the
    /// first `-scalajs-mapSourceURI` whose first URI it is under.
    pub fn source_uri(&self, path: &str) -> String {
        let file = Uri::file(&absolute(path));
        let mut mapped = self.maps.iter().filter_map(|(from, to)| {
            let rel = from.relativize(&file)?;
            Some(match to {
                Some(to) => to.resolve(rel).to_string(),
                None => rel.to_string(),
            })
        });
        mapped.next().unwrap_or_else(|| file.to_string())
    }
}

/// Reads the value of Boolean flag `name` as dotty's `setBoolean`.
fn flag(name: &str, value: Option<&str>) -> Result<bool, String> {
    match value.unwrap_or("") {
        "" => Ok(true),
        v if v.eq_ignore_ascii_case("true") => Ok(true),
        v if v.eq_ignore_ascii_case("false") => Ok(false),
        v => Err(format!("{v} is not a valid choice for Boolean flag {name}")),
    }
}

/// Reads one `uri1[->uri2]` of `-scalajs-mapSourceURI` (dotty's `JSPositions.sourceURIMaps`).
fn source_uri_map(map: &str) -> Result<(Uri, Option<Uri>), String> {
    let uris = java_split(map, MAP_ARROW);
    if uris.len() > 2 || uris.is_empty() {
        return Err(format!("{MAP_SOURCE_URI} needs one or two URIs as argument (separated by '->')."));
    }
    let parse = |s: &str| Uri::parse(s).ok_or_else(|| format!("{s} is not a valid URI"));
    Ok((parse(uris[0])?, uris.get(1).map(|s| parse(s)).transpose()?))
}

/// Splits `s` at `sep` as Java's `String.split`: without the trailing empty parts.
fn java_split<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    if !s.contains(sep) {
        return vec![s];
    }
    let mut parts: Vec<&str> = s.split(sep).collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    parts
}

/// Makes `path` absolute against the working directory as `java.io.File.getAbsolutePath`:
/// without repeated or trailing slashes.
fn absolute(path: &str) -> String {
    let joined = match path.starts_with('/') {
        true => path.to_owned(),
        false => {
            let cwd = std::env::current_dir().unwrap_or_default();
            format!("{}/{path}", cwd.to_string_lossy())
        }
    };
    let mut out = String::with_capacity(joined.len());
    for c in joined.chars() {
        if !(c == '/' && out.ends_with('/')) {
            out.push(c);
        }
    }
    if out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn reads_the_scalajs_settings() {
        let (s, rest) =
            Settings::read(&["-scalajs", "-deprecation", "-scalajs-mapSourceURI", "file:/w/->x/"]).unwrap();
        assert_eq!(rest, ["-deprecation"]);
        assert_eq!(s.source_uri("/w/a/B.scala"), "x/a/B.scala");
        let (s, _) = Settings::read(&["-scalajs-mapSourceURI:file:/v/,file:/w/a/"]).unwrap();
        assert_eq!(s.source_uri("/w/a/B.scala"), "B.scala");
        assert_eq!(s.source_uri("/u/B.scala"), "file:/u/B.scala");
        let (s, _) = Settings::read(&["-scalajs-genStaticForwardersForNonTopLevelObjects:TRUE"]).unwrap();
        assert!(s.forwarders_for_nested_objects);
    }

    #[test]
    fn refuses_as_dotty() {
        let err = |o: &[&str]| Settings::read(o).err();
        assert_eq!(
            err(&["-scalajs-genStaticForwardersForNonTopLevelObjects:maybe"]).as_deref(),
            Some(
                "maybe is not a valid choice for Boolean flag -scalajs-genStaticForwardersForNonTopLevelObjects"
            )
        );
        assert_eq!(
            err(&["-scalajs-mapSourceURI:a->b->c"]).as_deref(),
            Some("-scalajs-mapSourceURI needs one or two URIs as argument (separated by '->').")
        );
        assert_eq!(err(&["-scalajs-mapSourceURI:a{b"]).as_deref(), Some("a{b is not a valid URI"));
        assert_eq!(
            err(&["-scalajs-mapSourceURI", "-deprecation"]).as_deref(),
            Some("missing argument for option -scalajs-mapSourceURI")
        );
    }
}
