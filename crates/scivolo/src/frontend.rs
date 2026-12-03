//! The frontend for scripts: parser, typer and lowering into NIR files.

use libimage::Image;
use libs::SCALA;
use lower::Options;
use lower::directives::{directives, without_header};
use lower::script::{Script, is_script};
use macros::{Macros, Settings, VmMacros};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use syntax::source::SourceFile;
use tasty::Universe;

/// Why a script does not compile, and its errors or fatal warnings as dotty prints them.
pub struct Refused {
    pub why: String,
    pub errors: Vec<String>,
}

impl<T: Into<String>> From<T> for Refused {
    fn from(why: T) -> Self {
        Refused { why: why.into(), errors: Vec::new() }
    }
}

/// Writes the NIR files of the file named `file` on the command line, whose content is `text`,
/// under `classes` with compiler options `given`, its macro calls expanded by `macros`, prints its
/// warnings and returns the classes that define `main`. A `.sc` file is wrapped as scala-cli wraps
/// it (`Script`). Refuses syntax and type errors, warnings under `-Werror`, `//> using` directives
/// but options, dependencies and the Scala version, options and constructs the frontend does not
/// support, and files not in UTF-8.
pub fn compile(
    (file, text): (&str, &[u8]),
    image: Option<&'static Image>,
    classes: &Path,
    given: &[String],
    macros: &mut VmMacros<'_>,
) -> Result<Vec<String>, Refused> {
    let text = std::str::from_utf8(text).map_err(|_| "a file not in UTF-8")?;
    let mut options: Vec<&str> = given.iter().map(String::as_str).collect();
    options.extend(directives(text, SCALA).map_err(|d| format!("{d} is not supported"))?.options);
    let checked =
        Options::checked_to_run(&options).map_err(|o| format!("the typer does not support option `{o}`"))?;
    let image = image.ok_or("no library image")?;

    let path = Path::new(file);
    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let text = without_header(text);
    let script = is_script(path).then(|| Script::wrap(&name, file, &text));
    let shown = SourceFile::new(name, text);
    let source = script.as_ref().map_or(&shown, |s| &s.source);

    let mut located = source.clone();
    located.name = path.canonicalize().unwrap_or_default().to_string_lossy().into_owned();
    macros.sources = vec![located];
    macros.settings = Settings { quirks: macros.settings.quirks, ..checked.macros.clone() };
    let lowered = catch_unwind(AssertUnwindSafe(|| {
        let macros = Some(macros as &mut dyn Macros);
        lower::compile_with(&mut Universe::open_image(image), source, checked.config, macros)
    }));
    let mut compiled = lowered.map_err(|p| lower::output::panicked(p.as_ref()))?;
    if let Some(s) = &script {
        match &mut compiled {
            Ok((_, warnings)) => s.unwrap(warnings),
            Err(r) => s.unwrap(&mut r.diags),
        }
    }

    let (files, warnings) = compiled.map_err(|r| Refused {
        errors: match r.diags.items.is_empty() {
            true => Vec::new(),
            false => repl::compile_errors(&shown, &r.diags, WIDTH),
        },
        why: r.what,
    })?;
    let warnings = checked.shown_warnings(warnings);
    let lines = repl::compile_errors(&shown, &warnings, WIDTH);
    if let Some(why) = checked.fatal_refusal(&warnings) {
        return Err(Refused { why: why.into(), errors: lines });
    }
    lines.iter().for_each(|line| eprintln!("{line}"));

    Ok(lower::output::write_nir(files, classes)?)
}

/// The width compiler messages are drawn in.
const WIDTH: usize = 80;
