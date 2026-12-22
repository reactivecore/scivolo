//! A `.sc` script as scala-cli wraps it (its `ClassCodeWrapper`): the script is the body of class
//! `NAME$_`, which object `NAME_sc`'s `main` creates.

use std::path::Path;
use syntax::diag::Diagnostics;
use syntax::source::{Offset, SourceFile};

/// The extension of scripts.
const EXTENSION: &str = "sc";

/// Determines whether file `path` is a `.sc` script.
pub fn is_script(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == EXTENSION)
}

/// A script wrapped into a compilation unit that keeps its lines and columns.
pub struct Script {
    pub source: SourceFile,
    /// The length of the wrapper before the script.
    header: usize,
    /// The length of the script.
    len: usize,
}

impl Script {
    /// Wraps the script `text` of file `name`, whose `scriptPath` is `path`. The wrapper of
    /// `a.sc` has main class `a_sc`; the script sees the arguments as `args`.
    pub fn wrap(name: &str, path: &str, text: &str) -> Script {
        let base = name.strip_suffix(".sc").unwrap_or(name);
        let header = format!(
            "final class `{base}$_` {{
def args = `{base}_sc`.`args$`
def scriptPath = \"\"\"{path}\"\"\"
"
        );
        let footer = format!(
            "
}}

object `{base}_sc` {{
  private var `args$opt0` = Option.empty[Array[String]]
  def `args$set`(args: Array[String]): Unit = {{
    `args$opt0` = Some(args)
  }}
  def `args$opt`: Option[Array[String]] = `args$opt0`
  def `args$`: Array[String] = `args$opt`.getOrElse {{
    sys.error(\"No arguments passed to this script\")
  }}

  lazy val script = new `{base}$_`

  def main(args: Array[String]): Unit = {{
    `args$set`(args)
    val _ = script.hashCode()
  }}
}}

export `{base}_sc`.script as `{base}`
"
        );
        let unit = [&header, text, &footer].concat();
        let source = SourceFile::after_header(name, unit, header.lines().count());
        Script { source, header: header.len(), len: text.len() }
    }

    /// Moves the positions of `diags`, of the wrapped script, back into the script; those in the
    /// wrapper go to its nearest end.
    pub fn unwrap(&self, diags: &mut Diagnostics) {
        let at = |o: Offset| (o as usize).saturating_sub(self.header).min(self.len) as Offset;
        diags.items.iter_mut().for_each(|d| d.moved(at));
        diags.nowarns.iter_mut().for_each(|n| n.moved(at));
    }
}

#[cfg(test)]
mod tests {
    use super::Script;

    #[test]
    fn a_wrapped_script_keeps_its_lines_and_columns() {
        let text = "val a = 1\nprintln(a)\n";
        let source = Script::wrap("a.sc", "dir/a.sc", text).source;
        for (word, line, column) in [("val a", 0, 0), ("= 1", 0, 6), ("println", 1, 0)] {
            let at = source.text.find(word).unwrap() as u32;
            assert_eq!((source.shown_line(at), source.column(at)), (line, column), "{word}");
        }
        assert_eq!(source.shown_line(0), 0);
    }
}
