//! Several source files through the whole frontend as one unit, each referring to the others.

use crate::attributed::{
    Attributed, at_point, file_at, java_files, refusal, type_errors, typer_refusal, warnings_of,
};
use crate::isolated::Attempt;
use crate::output::Pickles;
use crate::{NirFile, Refusal};
use std::time::Duration;
use syntax::ast::Ast;
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::diag::{Diagnostic, Diagnostics, Level, Pass, ReportedAt};
use syntax::names::{FreshNames, Names};
use syntax::parse::Parser;
use syntax::source::{SourceFile, Sources};
use tasty::Universe;
use typer::inlining::Macros;
use typer::timings::{Stage, Started, Timings};
use typer::tpd::TNodeId;
use typer::{Fallback, MetUniques, Recorded, SourceUnit};

/// The NIR files and warnings of `files` under settings `cfg`, each file's language imports
/// added for it, typed together so that each sees the definitions of all, their macro calls
/// expanded through `macros`, or why they are refused; the warnings' offsets are those
/// of `Sources::new(files)`.
pub fn compile_sources(
    u: &mut Universe,
    files: &[SourceFile],
    cfg: Config,
    macros: Option<&mut dyn Macros>,
) -> Result<(Vec<NirFile>, Diagnostics), Refusal> {
    let generate = |l: &mut crate::Lower, root, _| crate::codegen::unit(l, root);
    compile_units(u, files, cfg, macros, (crate::Backend::Native, generate))
}

/// `compile_sources` with the phases for `backend` and `generate` in place of NIR generation;
/// except on `Native`, `generate` gets the TASTy of the top-level classes, pickled before the
/// inline calls expand.
pub fn compile_units<R>(
    u: &mut Universe,
    files: &[SourceFile],
    cfg: Config,
    macros: Option<&mut dyn Macros>,
    (backend, generate): (
        crate::Backend,
        impl FnOnce(&mut crate::Lower, TNodeId, Pickles) -> crate::Result<R>,
    ),
) -> Result<(R, Diagnostics), Refusal> {
    let (mut timings, unit) = (Timings::default(), (cfg, &MetUniques::default()));
    let compiled = compile_attributed(u, files, unit, (macros, false), (backend, generate), &mut timings);
    compiled.map(|a| (a.out, a.diags)).map_err(|mut r| r.swap_remove(0).refusal)
}

/// `compile_units`, its refusals attributed to the files they lie in: one or more, the first
/// the one `compile_units` gives; adds the time of its stages to `timings`. With `leaves_out`,
/// a unit whose only refusals suspend some files compiles the others without them. `met` are the
/// `$N$` names an earlier run of the files met.
pub fn compile_attributed<R>(
    u: &mut Universe,
    files: &[SourceFile],
    (cfg, met): (Config, &MetUniques),
    (macros, leaves_out): (Option<&mut dyn Macros>, bool),
    (backend, generate): (
        crate::Backend,
        impl FnOnce(&mut crate::Lower, TNodeId, Pickles) -> crate::Result<R>,
    ),
    timings: &mut Timings,
) -> Result<Attempt<R>, Vec<Attributed>> {
    let start = Started::now();
    if backend.as_jvm() {
        u.set_jvm_target();
    }
    let whole = |refusal| vec![Attributed { refusal, files: Vec::new() }];
    let sources = Sources::new(files).map_err(|e| whole(Refusal::new(e)))?;
    let java = java_files(u);
    let with_java = Sources::new(files.iter().chain(&java)).map_err(|e| whole(Refusal::new(e)))?;
    let errors_in = (&with_java, files.len());
    let (mut names, mut ast) = (Names::default(), Ast::default());
    let (mut fresh, mut parsed) = (FreshNames::default(), Diagnostics::default());
    let (mut units, mut syntax_errors) = (Vec::new(), Vec::new());
    for (i, &(base, source)) in sources.files().iter().enumerate() {
        u.profile_at(tasty::Place::file("parse", i));
        let mark = ast.mark();
        let mut p = Parser::new(source, &mut names, cfg);
        p.ast = std::mem::take(&mut ast);
        let root = p.parse();
        let file_cfg = p.s.cfg;
        let root =
            Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, source, file_cfg).unit(root);
        if p.s.diags.has_errors() {
            let what = format!("syntax errors in {}", source.name);
            let mut refusal = refusal(&what, &p.s.diags, &Sources::one(source));
            let moved = refusal.diags.items.iter_mut().chain(&mut refusal.warnings.items);
            moved.for_each(|d| d.moved(|o| o + base));
            syntax_errors.push(Attributed { refusal, files: vec![i] });
        } else {
            p.s.diags.items.iter_mut().for_each(|d| d.moved(|o| o + base));
            p.s.diags.mark_reported(0, ReportedAt { pass: Pass::Parser, file: i });
            parsed.items.append(&mut p.s.diags.items);
        }
        p.fresh.uniques.shift(base);
        fresh.include(i, &p.fresh);
        ast = p.ast;
        ast.shift_spans(mark, base);
        units.push(SourceUnit { root, start: base, cfg: file_cfg });
    }
    timings.add(Stage::Parse, start);
    if !syntax_errors.is_empty() {
        return Err(syntax_errors);
    }
    let mut typer = crate::TyperUnits::default();
    typer.source_names = files.iter().map(|f| f.tasty_path().to_owned()).collect();
    typer.sources = sources.files().iter().map(|&(base, f)| (f.clone(), base)).collect();
    typer.pickles_tasty = backend != crate::Backend::Native;
    typer.unpickled = (backend == crate::Backend::NativeWithTasty).then(Vec::new);
    typer.zinc_dependencies = cfg.zinc;
    typer.semanticdb = cfg.semanticdb;
    typer.file_group = cfg.file_group;
    typer.names_exchange = cfg.names_exchange;
    typer.late_refusals = backend == crate::Backend::Js;
    typer.keeps_suspended = leaves_out;
    typer.met_uniques = met.clone();
    let typed = typer.type_units(u, &mut ast, (&mut names, &mut fresh), &units, macros);
    timings.include(&typer.timings);
    drop(ast);
    let mut typed = match typed {
        Ok(typed) => typed,
        Err(Fallback::Unsupported { what, at, kind }) => {
            let all = match typer.refused.is_empty() {
                true => vec![Recorded { at, text: what, kind, error: None }],
                false => std::mem::take(&mut typer.refused),
            };
            let attributed = all.into_iter().map(|r| typer_refusal(&sources, &parsed, r));
            let mut attributed: Vec<Attributed> = attributed.collect();
            typer.errors.preceded_by(&parsed);
            attributed.extend(type_errors(&typer.errors, errors_in));
            return Err(attributed);
        }
        Err(Fallback::Errors(mut diags)) => {
            diags.preceded_by(&parsed);
            return Err(type_errors(&diags, errors_in));
        }
    };
    typed.diags.preceded_by(&parsed);
    let suspended = std::mem::take(&mut typed.suspended).into_iter();
    let suspended: Vec<Attributed> = suspended.map(|r| typer_refusal(&sources, &parsed, r)).collect();
    let left_out: Vec<usize> = suspended.iter().flat_map(|a| a.files.iter().copied()).collect();
    let in_kept_file = |d: &Diagnostic| !d.offset.is_some_and(|o| left_out.contains(&with_java.index(o)));
    let located = Sources::new(files).map_err(|e| whole(Refusal::new(e)))?;
    let cfgs: Vec<Config> = match units.is_empty() {
        true => vec![cfg],
        false => units.iter().map(|unit| unit.cfg).collect(),
    };
    let sources = (sources, cfgs.as_slice());
    let unpickled = typer.unpickled.take().unwrap_or_default().into_iter();
    let unpickled = unpickled.map(|(at, what)| format!("{what}{}", at_point(&located, at))).collect();
    let (dependencies, outlines) = (std::mem::take(&mut typed.dependencies), typed.outlines.split_off(0));
    let (classes, semanticdb) = (std::mem::take(&mut typed.pickles), std::mem::take(&mut typed.semanticdb));
    let pickles = Pickles { classes, refused: unpickled, dependencies, semanticdb, outlines };
    let unit = (typed.root, crate::Waiting::of(&mut typed, &mut typer, left_out.clone()));
    let met_uniques = std::mem::take(&mut typer.met_uniques);
    drop(typer);
    typed.tpd.shrink();
    let (mut in_backend, mut codegen, start) = (false, Duration::ZERO, Started::now());
    let generate = |l: &mut crate::Lower, root| {
        l.tpd.shrink();
        let start = Started::now();
        let out = generate(l, root, pickles).inspect_err(|_| in_backend = true);
        codegen = start.elapsed();
        out
    };
    let trees = (&mut typed.tpd, &mut typed.diags);
    let lowered =
        crate::lower_trees_after_prep(u, trees, unit, (&mut names, &mut fresh), sources, (backend, generate));
    let kept_error = |d: &Diagnostic| d.level == Level::Error && in_kept_file(d);
    if lowered.is_ok() || typed.diags.items.iter().any(kept_error) {
        typed.diags.items.retain(in_kept_file);
    }
    timings.add_duration(Stage::Codegen, codegen);
    timings.add_duration(Stage::Lowering, start.elapsed().saturating_sub(codegen));
    if typed.diags.has_errors() {
        return Err(type_errors(&typed.diags, errors_in));
    }
    let out = lowered.map_err(|e| {
        let stage = match (in_backend, backend) {
            _ if e.by_typer => "the typer",
            (true, crate::Backend::Jvm) => "the JVM backend",
            (true, crate::Backend::Js) => "the Scala.js backend",
            _ => "the lowering",
        };
        let what = format!("{stage} does not support {}{}", e.what, at_point(&located, e.at));
        let refusal = Refusal { warnings: warnings_of(&typed.diags), ..Refusal::new(what) };
        vec![Attributed { refusal, files: file_at(&located, e.at) }]
    })?;
    Ok(Attempt { out, diags: typed.diags, suspended, met_uniques })
}
