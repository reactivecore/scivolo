// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/printing/Texts.scala
//   compiler/src/dotty/tools/dotc/printing/RefinedPrinter.scala
//! dotty's printer texts and their layout in a page width, for the trees of implicit searches.

/// dotty's page width, in which its printer lays out a tree.
pub const PAGE_WIDTH: usize = 80;
/// How far dotty's layout indents a text that goes on a line of its own.
const INDENT_MARGIN: usize = 2;

/// A text of dotty's printer (`Texts.Text`) without vertical parts; the parts are in order.
#[derive(Clone)]
pub enum Text {
    Str(String),
    /// Parts laid out on one line where they fit, else split between them.
    Fluid(Vec<Text>),
    /// Parts laid out on one line where they fit, else on a line of their own.
    Closed(Vec<Text>),
}

use Text::{Closed, Fluid, Str};

impl Text {
    /// Concatenates `self` and `that` as dotty's `~` does.
    pub fn then(self, that: Text) -> Text {
        match (self, that) {
            (a, b) if a.is_empty() => b,
            (a, b) if b.is_empty() => a,
            (Fluid(mut a), Fluid(b)) => {
                a.extend(b);
                Fluid(a)
            }
            (Fluid(mut a), b) => {
                a.push(b);
                Fluid(a)
            }
            (a, Fluid(mut b)) => {
                b.insert(0, a);
                Fluid(b)
            }
            (a, b) => Fluid(vec![a, b]),
        }
    }

    /// Closes the text, which then goes on a line of its own where it does not fit (`close`).
    pub fn close(self) -> Text {
        match self {
            Fluid(parts) => Closed(parts),
            t => t,
        }
    }

    /// Lays out the text in `width` columns and prints it, its lines without trailing spaces
    /// (`mkString`).
    pub fn laid_out(&self, width: usize) -> String {
        let mut lines = Vec::new();
        self.layout(width as isize).print(&mut lines);
        lines.join("\n")
    }

    fn is_empty(&self) -> bool {
        match self {
            Str(s) => s.is_empty(),
            Fluid(parts) | Closed(parts) => parts.iter().all(Text::is_empty),
        }
    }

    fn parts(&self) -> Vec<Text> {
        match self {
            Str(_) => vec![self.clone()],
            Fluid(parts) | Closed(parts) => parts.clone(),
        }
    }

    fn remaining(&self, width: isize) -> isize {
        match self {
            Str(s) => width - s.chars().count() as isize,
            Fluid(parts) | Closed(parts) => {
                let mut width = width;
                for part in parts.iter().rev() {
                    width = part.remaining(width);
                    if width < 0 {
                        return width;
                    }
                }
                width
            }
        }
    }

    fn last_line(&self) -> &str {
        match self {
            Str(s) => s,
            Fluid(parts) | Closed(parts) => parts.last().map_or("", Text::last_line),
        }
    }

    fn append_to_last_line(self, that: Text) -> Text {
        match (self, that) {
            (Str(a), Str(b)) => Str(a + &b),
            (Fluid(mut parts) | Closed(mut parts), Str(b)) => {
                match parts.last_mut() {
                    Some(Str(a)) => a.push_str(&b),
                    _ => parts.push(Str(b)),
                }
                Fluid(parts)
            }
            (this, that) => that.parts().into_iter().fold(this, Text::append_to_last_line),
        }
    }

    fn append_indented(self, that: &Text, width: isize) -> Text {
        let mut parts = self.parts();
        parts.push(that.layout(width - INDENT_MARGIN as isize).indented());
        Fluid(parts)
    }

    fn append(self, width: isize, that: Text) -> Text {
        if self.is_empty() {
            return that.layout(width);
        }
        if that.is_empty() {
            return self;
        }
        let rest = width - self.last_line().chars().count() as isize;
        match that {
            _ if that.remaining(rest) >= 0 => self.append_to_last_line(that),
            Fluid(parts) => parts.into_iter().fold(self, |this, part| this.append(width, part)),
            _ => self.append_indented(&that, width),
        }
    }

    fn layout(&self, width: isize) -> Text {
        match self {
            Str(_) => self.clone(),
            Fluid(parts) | Closed(parts) => {
                parts.iter().cloned().fold(Str(String::new()), |this, part| this.append(width, part))
            }
        }
    }

    fn indented(self) -> Text {
        match self {
            Str(s) => Str(format!("{}{s}", " ".repeat(INDENT_MARGIN))),
            Fluid(parts) | Closed(parts) => Fluid(parts.into_iter().map(Text::indented).collect()),
        }
    }

    fn print(&self, lines: &mut Vec<String>) {
        match self {
            Str(s) => lines.push(s.trim_end_matches(' ').to_owned()),
            Fluid(parts) | Closed(parts) => parts.iter().for_each(|p| p.print(lines)),
        }
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Text {
        Str(s.to_owned())
    }
}

/// Joins `texts` with `sep` as dotty's `Text(xs, sep)` does: each but the last closed with it.
pub fn joined(texts: Vec<Text>, sep: &str) -> Text {
    let mut texts: Vec<Text> = texts.into_iter().filter(|t| !t.is_empty()).collect();
    let Some(last) = texts.pop() else { return Str(String::new()) };
    texts.into_iter().rev().fold(last, |rest, t| t.then(sep.into()).close().then(rest))
}

/// The text of a tree as dotty's `RefinedPrinter` makes it: its parts concatenated and closed.
pub fn tree(parts: Vec<Text>) -> Text {
    parts.into_iter().fold(Str(String::new()), Text::then).close()
}
