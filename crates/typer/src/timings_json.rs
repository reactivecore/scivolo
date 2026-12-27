//! The timings of a run as JSON (`--timings-json`).

use crate::timings::{Stage, Timings};
use std::collections::BTreeMap;
use std::time::Duration;

/// A source file of a run: its name and the size of its text.
pub struct FileSize {
    pub name: String,
    pub lines: usize,
    pub bytes: usize,
}

/// The self time per phase of a file outside its classes, of a class, or of the unit outside
/// both.
type Phases = BTreeMap<&'static str, Duration>;

impl Timings {
    /// Formats the run of `files` that took `total` as one JSON object:
    /// - `total_s`, `stages` (wall time per stage, as `--timings`) and `unattributed_s`, the rest
    ///   of the total;
    /// - `profiled_s`, the time from opening the class path to code generation, split into self times that add
    ///   up to it: `phases` sums them per phase, `unit`, `files` and `classes` hold the parts
    ///   charged to no file, to a file outside its classes, and to a class. A definition
    ///   completed on demand is charged to its own file and class, in the phase that needed it;
    /// - `counters`.
    pub fn json(&self, total: Duration, files: &[FileSize]) -> String {
        let (mut phases, mut unit) = (Phases::new(), Phases::new());
        let mut in_files: BTreeMap<u32, Phases> = BTreeMap::new();
        let mut classes: BTreeMap<&str, (Option<u32>, u32, Phases)> = BTreeMap::new();
        for row in &self.rows {
            *phases.entry(row.phase).or_default() += row.spent;
            let part = match (&row.class, row.file) {
                (Some(class), _) => {
                    let (file, bytes, part) = classes.entry(class).or_default();
                    (*file, *bytes) = (file.or(row.file), row.bytes.max(*bytes));
                    part
                }
                (None, Some(file)) => in_files.entry(file).or_default(),
                (None, None) => &mut unit,
            };
            *part.entry(row.phase).or_default() += row.spent;
        }

        let name =
            |file: Option<u32>| files.get(file.map_or(usize::MAX, |f| f as usize)).map(|f| f.name.as_str());
        let stages = Stage::ALL.iter().map(|&s| format!("{}: {}", quoted(s.name()), seconds(self.get(s))));
        let file_rows = files.iter().enumerate().map(|(i, f)| {
            let part = in_files.remove(&(i as u32)).unwrap_or_default();
            let (name, lines, bytes) = (quoted(&f.name), f.lines, f.bytes);
            format!(
                "{{\"file\": {name}, \"lines\": {lines}, \"bytes\": {bytes}, \"phases\": {}}}",
                object(&part)
            )
        });
        let class_rows = classes.iter().map(|(class, (file, bytes, part))| {
            let (class, file) = (quoted(class), quoted(name(*file).unwrap_or("")));
            format!(
                "{{\"class\": {class}, \"file\": {file}, \"bytes\": {bytes}, \"phases\": {}}}",
                object(part)
            )
        });
        let c = self.counters;
        let counters = [
            ("subtype_checks", c.subtype_checks),
            ("implicit_searches", c.implicit_searches),
            ("completions", c.completions),
            ("inline_expansions", c.inline_expansions),
        ];
        let counters = counters.iter().map(|(name, n)| format!("{}: {n}", quoted(name)));
        let staged: Duration = Stage::ALL.iter().map(|&s| self.get(s)).sum();
        let fields = [
            format!("\"total_s\": {}", seconds(total)),
            format!("\"stages\": {{{}}}", joined(stages, ", ")),
            format!("\"unattributed_s\": {}", seconds(total.saturating_sub(staged))),
            format!("\"profiled_s\": {}", seconds(phases.values().sum())),
            format!("\"phases\": {}", object(&phases)),
            format!("\"unit\": {}", object(&unit)),
            format!("\"counters\": {{{}}}", joined(counters, ", ")),
            format!("\"files\": [\n{}\n]", joined(file_rows, ",\n")),
            format!("\"classes\": [\n{}\n]", joined(class_rows, ",\n")),
        ];
        format!("{{\n{}\n}}\n", fields.join(",\n"))
    }
}

fn joined(items: impl Iterator<Item = String>, separator: &str) -> String {
    items.collect::<Vec<_>>().join(separator)
}

fn object(phases: &Phases) -> String {
    let fields = phases.iter().map(|(phase, &spent)| format!("{}: {}", quoted(phase), seconds(spent)));
    format!("{{{}}}", joined(fields, ", "))
}

fn seconds(d: Duration) -> String {
    format!("{:.6}", d.as_secs_f64())
}

fn quoted(text: &str) -> String {
    let escaped = text.chars().flat_map(|c| match c {
        '"' | '\\' => vec!['\\', c],
        c if c.is_control() => vec![' '],
        c => vec![c],
    });
    format!("\"{}\"", escaped.collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tasty::ProfileRow;

    #[test]
    fn parts_add_up_to_the_profiled_time() {
        let row = |phase, file, class: Option<&str>, ms| ProfileRow {
            phase,
            file,
            class: class.map(str::to_owned),
            bytes: 40,
            spent: Duration::from_millis(ms),
        };
        let mut timings = Timings::default();
        timings.add_duration(Stage::Bodies, Duration::from_millis(60));
        timings.rows.extend([
            row("bodies", None, None, 10),
            row("bodies", Some(0), None, 20),
            row("bodies", Some(0), Some("a.B"), 30),
            row("erasure", None, Some("a.B"), 5),
        ]);
        let files = [FileSize { name: "a \"b\".scala".into(), lines: 3, bytes: 50 }];
        let json = timings.json(Duration::from_millis(100), &files);
        assert!(json.contains("\"unattributed_s\": 0.040000"), "{json}");
        assert!(json.contains("\"profiled_s\": 0.065000"), "{json}");
        assert!(json.contains("\"phases\": {\"bodies\": 0.060000, \"erasure\": 0.005000}"), "{json}");
        assert!(json.contains("\"unit\": {\"bodies\": 0.010000}"), "{json}");
        let file = "{\"file\": \"a \\\"b\\\".scala\", \"lines\": 3, \"bytes\": 50, \"phases\": {\"bodies\": 0.020000}}";
        assert!(json.contains(file), "{json}");
        let class = "{\"class\": \"a.B\", \"file\": \"a \\\"b\\\".scala\", \"bytes\": 40, \
                     \"phases\": {\"bodies\": 0.030000, \"erasure\": 0.005000}}";
        assert!(json.contains(class), "{json}");
    }
}
