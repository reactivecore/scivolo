//! The files of a `-d` compile: the NIR of its classes and the TASTy of its top-level classes,
//! each with its source and what sbt's Zinc knows of its class.

use jvmgen::NonLocal;
use jvmgen::report::Product;
use jvmgen::suspended::Output;
use lower::output::{Lowered, NirFile, Pickles, nir_with_tasty};
use lower::{Lower, Unsupported};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// The NIR and TASTy files of a unit, and each one's entry in the report, in the same order: the
/// NIR files, then the TASTy files; of several runs, each run's after those of the run before.
#[derive(Default)]
pub struct Outputs {
    pub lowered: Lowered,
    pub written: Vec<Written>,
}

/// A file written, as `jvmgen::report::Product` names it, owning what Zinc knows of its class.
pub struct Written {
    path: String,
    binary: String,
    source: usize,
    non_local: Option<NonLocal>,
    main: bool,
}

impl Output for Outputs {
    fn is_empty(&self) -> bool {
        self.lowered.nir.is_empty()
    }

    fn include(&mut self, later: Self) {
        self.lowered.nir.extend(later.lowered.nir);
        self.lowered.tasty.extend(later.lowered.tasty);
        self.lowered.unpickled.extend(later.lowered.unpickled);
        self.written.extend(later.written);
    }

    fn files(&self) -> Vec<(String, &[u8])> {
        self.lowered.files()
    }
}

impl Outputs {
    /// Lists the files as the report names them.
    pub fn products(&self) -> Vec<Product<'_>> {
        self.written.iter().map(Written::product).collect()
    }
}

impl Written {
    fn product(&self) -> Product<'_> {
        Product {
            path: self.path.clone(),
            binary: self.binary.clone(),
            source: self.source,
            non_local: self.non_local.as_ref(),
            main: self.main,
        }
    }
}

/// Generates the NIR and TASTy files of lowered unit `root`, `pickles` the TASTy of its
/// top-level classes, with what Zinc knows of each class under `zinc`. Refuses a NIR file of no
/// class and a TASTy file of a class without NIR, whose source is unknown.
pub fn generate(l: &mut Lower, root: TNodeId, pickles: Pickles, zinc: bool) -> lower::Result<Outputs> {
    let pickled: Vec<SymbolId> = pickles.classes.iter().map(|p| p.class).collect();
    let lowered = nir_with_tasty(l, root, pickles)?;
    let mut written = Vec::new();
    for f in &lowered.nir {
        written.push(nir_file(l, f, zinc)?);
    }
    for (t, class) in lowered.tasty.iter().zip(pickled) {
        let origin = lowered.nir.iter().filter_map(|f| f.origin).find(|o| o.class == class);
        let Some(origin) = origin else {
            return Err(Unsupported::new(
                Span::NONE,
                format!("the TASTy file {} of a class without NIR", t.path),
            ));
        };
        let binary = t.path.strip_suffix(".tasty").unwrap_or(&t.path).replace('/', ".");
        written.push(Written {
            path: t.path.clone(),
            binary,
            source: origin.source,
            non_local: None,
            main: false,
        });
    }
    Ok(Outputs { lowered, written })
}

/// The report's entry of NIR file `f`; with what Zinc knows of its class under `zinc`: of the
/// class it defines, or the name of the object of a mirror class; none for the class of a
/// closure.
fn nir_file(l: &mut Lower, f: &NirFile, zinc: bool) -> lower::Result<Written> {
    let Some(origin) = f.origin else {
        return Err(Unsupported::new(Span::NONE, format!("the NIR file {} of no class", f.name)));
    };
    let main = nir::mains::defined(&f.bytes)
        .map_err(|e| Unsupported::new(Span::NONE, format!("{}: {e}", f.name)))?;
    let class = l.u.binary_name(origin.class);
    let non_local = match zinc {
        true if class == f.name => jvmgen::non_local(l, origin.class),
        true if class.strip_suffix('$') == Some(&f.name) => {
            Some(NonLocal { name: jvmgen::scala_name(l.u, origin.class), api: None })
        }
        _ => None,
    };
    let path = format!("{}.nir", f.name.replace('.', "/"));
    Ok(Written { path, binary: f.name.clone(), source: origin.source, non_local, main: main.is_some() })
}
