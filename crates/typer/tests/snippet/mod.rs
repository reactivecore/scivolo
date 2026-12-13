//! The universe of the library, and Scala snippets typed in it.
#![allow(dead_code)]

use std::path::PathBuf;
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::names::Names;
use syntax::parse::Parser;
use syntax::source::SourceFile;
use tasty::{SymbolId, Universe};
use testprograms::{libs_dir, present};
use typer::tpd::{TNodeId, Tpd, Tree};
use typer::{Fallback, Typed, Units, dump};

/// Locates the library's jars, if they are fetched.
pub fn jars() -> Option<Vec<PathBuf>> {
    present(dump::library_jars(&libs_dir()))
}

/// Opens the library, if it is fetched.
pub fn universe() -> Option<Universe> {
    Some(Universe::open(&jars()?).expect("the library"))
}

/// A typed snippet, with accessors of its definitions by name.
pub struct Snippet {
    pub u: Universe,
    pub tpd: Tpd,
    pub names: Names,
    pub root: TNodeId,
}

/// Types `text`, if the library is fetched; panics if it has errors or is refused.
pub fn typed(text: &str) -> Option<Snippet> {
    let mut u = universe()?;
    let mut names = Names::default();
    let typed = type_text(&mut u, &mut names, text, &[]).unwrap_or_else(|e| panic!("{e} in:\n{text}"));
    Some(Snippet { u, tpd: typed.tpd, names, root: typed.root })
}

/// Types `text` with compiler options `options` in `u`: the typed unit, what the typer does not
/// support, or the messages of the errors.
pub fn type_text(u: &mut Universe, names: &mut Names, text: &str, options: &[&str]) -> Result<Typed, String> {
    let source = SourceFile::new("snippet.scala", text);
    let mut p = Parser::new(&source, names, Config::from_options(options));
    let root = p.parse();
    let cfg = p.s.cfg;
    let root = Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, &source, cfg).unit(root);
    assert!(!p.s.diags.has_errors(), "syntax errors in:\n{text}");
    <Units>::default().type_unit(u, &mut p.ast, (p.s.names, &mut p.fresh), (root, cfg), None).map_err(|e| {
        match e {
            Fallback::Unsupported { what, .. } => what,
            Fallback::Errors(d) => {
                format!("{:?}", d.unique().iter().map(|d| &d.message).collect::<Vec<_>>())
            }
        }
    })
}

impl Snippet {
    /// Lists the trees of the snippet, outer ones first.
    pub fn trees(&self) -> Vec<TNodeId> {
        self.tpd.fold(Vec::new(), self.root, &mut |mut out, t| {
            out.push(t);
            out
        })
    }

    /// Finds the value, method or type definition named `name`, the first if several are.
    pub fn def(&self, name: &str) -> TNodeId {
        let named = |t: &TNodeId| match *self.tpd.tree(*t) {
            Tree::ValDef { name: n, .. } | Tree::DefDef { name: n, .. } | Tree::TypeDef { name: n, .. } => {
                self.names.text(n.name) == name
            }
            _ => false,
        };
        self.trees().into_iter().find(named).unwrap_or_else(|| panic!("no definition of {name}"))
    }

    /// Returns the symbol of definition `name`.
    pub fn symbol(&self, name: &str) -> SymbolId {
        self.tpd.sym(self.def(name)).unwrap_or_else(|| panic!("{name} has no symbol"))
    }

    /// Returns the right-hand side of value or method `name`.
    pub fn rhs(&self, name: &str) -> TNodeId {
        match *self.tpd.tree(self.def(name)) {
            Tree::ValDef { rhs: Some(rhs), .. } | Tree::DefDef { rhs: Some(rhs), .. } => rhs,
            _ => panic!("{name} has no right-hand side"),
        }
    }
}
