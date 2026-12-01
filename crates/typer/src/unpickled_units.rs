use crate::inlining::Macros;
use crate::tpd::{TNodeId, Tpd};
use crate::{Fallback, Typed, Typer, Units};
use syntax::ast::{Ast, Span, Tree};
use syntax::config::SourceVersion;
use syntax::names::{FreshNames, Names};
use tasty::{FileId, Universe};

impl Units {
    /// Completes unit `root` of `tpd`, a TASTy file read whole, as dotty's `-from-tasty` run goes
    /// on from `Inlining`: TASTy holds the trees after `PostTyper`, with their synthetic members
    /// and super accessors, so only the inline calls expand, macro calls through `macros`, with
    /// the default source version of the compiler that wrote TASTy file `file`. Refused where an
    /// inline call does not expand, by the refusal of the first.
    pub fn finish_unpickled(
        &mut self,
        u: &mut Universe,
        (tpd, root): (Tpd, TNodeId),
        file: FileId,
        (names, fresh): (&mut Names, &mut FreshNames),
        macros: Option<&mut dyn Macros>,
    ) -> Result<Typed, Fallback> {
        self.refused.clear();
        let mut ast = Ast::default();
        let unit = ast.node(Tree::Empty);
        let mut cfg = syntax::config::Config::from_options(&[]);
        if let Some(v) = u.tasty_minor(file).and_then(SourceVersion::of_compiler) {
            cfg.source_version = v;
        }
        let outer = u.match_type_rules;
        let typer = Typer::new(u, (&mut ast, unit), (names, fresh), cfg, &mut self.syms);
        let mut typer = typer.map_err(|what| Fallback::Unsupported { at: Span::NONE, what })?;
        typer.tpd = tpd;
        typer.macros = macros.map(|m| m as &mut dyn Macros);
        typer.record_tasty_call_ctxs(root);

        let refusals = typer.with_inlining(false, |i| i.run_all(root));
        self.refused.extend(refusals);
        self.refused.extend(typer.take_refusals());
        if std::mem::take(&mut typer.u.reductions_exhausted) {
            self.refused.push((Span::NONE, "match type reduction over the reduction budget".into()));
        }
        if std::mem::take(&mut typer.u.aliases_exhausted) {
            self.refused.push((Span::NONE, tasty::ALIASES_TOO_DEEP.into()));
        }
        if std::mem::take(&mut typer.u.subtypes_exhausted) {
            self.refused.push((Span::NONE, tasty::SUBTYPES_TOO_DEEP.into()));
        }
        if std::mem::take(&mut typer.u.erasure_exhausted) {
            self.refused.push((Span::NONE, tasty::ARRAY_OF_ITSELF.into()));
        }

        self.syms = std::mem::take(&mut typer.syms);
        self.syms.end_unit(typer.u);
        typer.u.match_type_rules = outer;
        if let Some((at, what)) = self.refused.first().cloned() {
            return Err(Fallback::Unsupported { at, what });
        }
        if typer.diags.has_errors() {
            return Err(Fallback::Errors(typer.diags));
        }
        Ok(Typed {
            tpd: typer.tpd,
            root,
            diags: typer.diags,
            pickles: Vec::new(),
            dependencies: Default::default(),
            late_refusal: None,
            export_diags: None,
        })
    }
}
