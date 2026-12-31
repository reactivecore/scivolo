// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PickleQuotes.scala
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! dotty's `Splicing` and `PickleQuotes`: `'{ e }` applied to its
//! `Quotes` becomes `quotes.asInstanceOf[QuoteUnpickler].unpickleExprV2[T](pickled, null, holes)`,
//! `Type.of[T](quotes)` an `unpickleTypeV2[T](pickled, tags)`.

mod avoid;
mod bound;
mod cancelled;
mod captured_apps;
mod captured_types;
mod class_bound;
mod heal;
mod hole_lambda;
mod holes;
mod places;
mod reflect;
mod splicing;
mod staged_trees;
mod strings;
mod tags;
mod type_quotes;
mod values;

pub use tags::{annotate_new, substitute};

use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::tpnme;
use places::Place;
use syntax::ast::{Span, TName};
use tasty::tags::INLINE;
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::pickle::{QuoteSource, pickle_positioned_quote};
use typer::tpd::{TNodeId, Tree, Walk, traverse};
use typer::unpickle::QuoteHole;

use tasty::defn::{RUNTIME_QUOTE as QUOTE, RUNTIME_SPLICE as SPLICE};

/// A term quote applied to its `Quotes`: the quote, its body, its type argument and `quotes`.
struct Quoted {
    quote: TNodeId,
    body: TNodeId,
    tpe: TypeId,
    quotes: TNodeId,
}

/// Lowers the term quotes of unit `root`, owned by `owner`, outside its inline methods.
pub fn transform(l: &mut Lower, root: TNodeId, owner: SymbolId) -> Result<()> {
    cancelled::cancel(l, root, owner);
    let stats: Vec<(TNodeId, SymbolId)> = match l.tpd.tree(root) {
        Tree::PackageDef { .. } => l.tpd.owned_children(root, owner).collect(),
        _ => vec![(root, owner)],
    };
    stats.into_iter().try_for_each(|(t, owner)| {
        let span = l.tpd.span(t);
        let file = span.exists().then(|| l.sources.index(span.in_own_source().start()));
        pickle_all(l, t, owner, &Place { file, library: None })
    })
}

/// Lowers the quotes under `root` in `owner` at `at`, outside its inline methods.
fn pickle_all(l: &mut Lower, root: TNodeId, owner: SymbolId, at: &Place) -> Result<()> {
    let mut result = Ok(());
    traverse(l, root, owner, &mut |l, t, owner| {
        if matches!(l.tpd.tree(t), Tree::DefDef { .. }) && l.tpd.sym(t).is_some_and(|s| has(l.u, s, INLINE)) {
            return Walk::Skip;
        }
        if let Some((inner, expansion)) = at.of_expansion(l, t) {
            let Tree::Inlined { bindings, .. } = *l.tpd.tree(t) else { return Walk::Children };
            let bindings = l.tpd.items(bindings).to_vec();
            let done = bindings.into_iter().try_for_each(|b| pickle_all(l, b, owner, at));
            result = done.and_then(|()| pickle_all(l, expansion, owner, &inner));
            return if result.is_ok() { Walk::Skip } else { Walk::Stop };
        }
        let done = match (quoted(l, t), type_quotes::quoted(l, t)) {
            (Some(q), _) => pickle(l, t, q, owner, at),
            (None, Some(q)) => type_quotes::pickle(l, t, q, owner, at),
            (None, None) => return Walk::Children,
        };
        match done {
            Ok(()) => Walk::Children,
            Err(e) => {
                result = Err(e);
                Walk::Stop
            }
        }
    });
    result
}

/// `t` as a term quote applied to its `Quotes`: `quote[T](body).apply(quotes)`.
fn quoted(l: &Lower, t: TNodeId) -> Option<Quoted> {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return None };
    let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { return None };
    let (body, tpe) = staged(l, qualifier, QUOTE)?;
    let &[quotes] = l.tpd.items(args) else { return None };
    Some(Quoted { quote: qualifier, body, tpe, quotes })
}

/// The argument and type argument of `t` if it calls `method[T](arg)`.
fn staged(l: &Lower, t: TNodeId, method: &str) -> Option<(TNodeId, TypeId)> {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return None };
    let Tree::TypeApply { fun: m, args: targs } = *l.tpd.tree(fun) else { return None };
    let sym = l.tpd.sym(m)?;
    if l.u.full_name(sym) != method {
        return None;
    }
    match (l.tpd.items(args), l.tpd.items(targs)) {
        (&[arg], &[targ]) => Some((arg, l.tpd.tpe(targ))),
        _ => None,
    }
}

/// Makes quote application `t` in `owner` at `at` the call unpickling the quote (dotty's
/// `pickleAsTasty`).
fn pickle(l: &mut Lower, t: TNodeId, q: Quoted, owner: SymbolId, at: &Place) -> Result<()> {
    let span = l.tpd.span(q.quote);
    if let Some(lit) = literal(l, q.body) {
        return values::lifted(l, t, &q, lit, owner);
    }
    let tags = l.tpd.quote_tags(t).to_vec();
    let used = heal::heal(l, q.body, &tags)?;
    let mut holes = holes::extract(l, q.body, owner)?;
    let (body, type_holes, tag_refs) = tags::encode(l, q.body, (&tags, &used), owner)?;
    holes.holes.extend(type_holes);
    holes.contents.iter().try_for_each(|&(c, _)| pickle_all(l, c, owner, at))?;
    let call = inline_call_trace(l, owner, span.to_synthetic());
    let bindings = l.tpd.list(&[]);
    let body_tpe = l.tpd.tpe(q.body);
    let root = l.tpd.node(
        Tree::Inlined { call: Some(call), bindings, expansion: body },
        span.to_synthetic(),
        Some(body_tpe),
        None,
    );
    let pickled = pickled(l, root, &holes.holes, span, at)?;
    let types = types(l, &tag_refs);
    let term_holes = hole_lambda::lambda(l, &holes.contents, owner);
    let call =
        unpickled(l, q.quotes, ("unpickleExprV2", "scala.quoted.Expr", q.tpe), &[pickled, types, term_holes]);
    let call = l.with_span(call, l.tpd.span(body));
    l.copy_node(t, call);
    Ok(())
}

/// The string literal of the TASTy of quote `root` at `span` with holes `holes`, at `at`: in its
/// source file if known, else in the one `span` is in.
fn pickled(l: &mut Lower, root: TNodeId, holes: &[QuoteHole], span: Span, at: &Place) -> Result<TNodeId> {
    let files = l.sources.files();
    let own = match (span.without_inlined_call().is_in_other_source(), at.file) {
        (true, Some(file)) => file,
        _ => l.sources.index(span.in_own_source().start()),
    };
    let file = at.file.unwrap_or(own);
    let (base, unit) = files[file];
    let mut source = QuoteSource::of(files[own].1.tasty_path().to_owned(), unit, base);
    source.others = files.iter().filter(|&&(b, _)| b != base).map(|&(b, f)| (f, b)).collect();
    source.compact_annotations = l.options.compact_annotations.get(file).is_none_or(|&c| c);
    source.library = at.library.clone();
    let bytes = pickle_positioned_quote((&mut *l.u, &mut *l.tpd, &mut *l.names), root, holes, &source)
        .or_else(|r| unsupported(span, format!("quotes with {}", r.text)))?;
    strings::pickled(l, &bytes).or_else(|()| unsupported(span, "quotes whose TASTy takes several strings"))
}

/// `quotes.asInstanceOf[QuoteUnpickler].meth[T](args)` of type `C[T]`.
fn unpickled(
    l: &mut Lower,
    quotes: TNodeId,
    (meth, class, t): (&str, &str, TypeId),
    args: &[TNodeId],
) -> TNodeId {
    let unpickler = l.u.class_ref("scala.quoted.runtime.QuoteUnpickler");
    let unpickler_class = l.u.class_symbol(unpickler).expect("QuoteUnpickler");
    let meth = l.u.decl(unpickler_class, meth).ok().and_then(|d| d.first().copied()).expect("an unpickler");
    let quotes = l.ensure_conforms(quotes, unpickler);
    let fun = l.select(quotes, meth, Span::NONE);
    let fun = l.positioned(fun);
    let info = l.u.info(meth);
    let Some((binder, names, result)) = l.u.poly(info).map(|p| (p.binder, p.names(), p.result)) else {
        panic!("an unpickler")
    };
    let instance = l.u.subst(result, binder, &names, &[t]);
    let targ = l.type_tree(t, Span::NONE);
    let fun = l.build().type_apply(fun, &[targ], instance, Span::NONE);
    let fun = l.positioned(fun);
    let class = l.u.class_ref(class);
    let tpe = l.u.intern_applied(class, &[t]);
    let call = l.apply(fun, args, tpe, Span::NONE);
    l.positioned(call)
}

/// The literal `t` is, past blocks and `Inlined` trees without statements (dotty's `getLiteral`).
fn literal(l: &Lower, t: TNodeId) -> Option<TNodeId> {
    match *l.tpd.tree(t) {
        Tree::Literal { .. } => Some(t),
        Tree::Block { stats, expr } if l.tpd.items(stats).is_empty() => literal(l, expr),
        Tree::Inlined { bindings, expansion, .. } if l.tpd.items(bindings).is_empty() => {
            literal(l, expansion)
        }
        _ => None,
    }
}

/// A reference to the top-level class of `sym`, at `span` (dotty's `inlineCallTrace`).
fn inline_call_trace(l: &mut Lower, sym: SymbolId, span: Span) -> TNodeId {
    let mut top = sym;
    while let Some(o) = l.u.symbol(top).owner.filter(|&o| l.u.symbol(o).kind != Kind::Package) {
        top = o;
    }
    let tpe = l.u.intern_type(Type::Sym(None, top));
    let name = l.u.symbol(top).name.clone();
    let name = TName { name: l.names.intern(&name), is_type: true };
    l.tpd.node(Tree::Ident { name }, span, Some(tpe), Some(top))
}

/// `null` without tags, else the sequence literal of `refs` of `Type[? <: AnyKind]` elements.
fn types(l: &mut Lower, refs: &[TNodeId]) -> TNodeId {
    if refs.is_empty() {
        return l.null_literal(Span::NONE);
    }
    let [class, any_kind, seq] = ["quoted.Type", tpnme::ANY_KIND, "collection.immutable.Seq"]
        .map(|c| l.u.class_ref(&format!("scala.{c}")));
    let bounds = l.u.intern_type(Type::Bounds(tasty::NOTHING, any_kind));
    let elem = l.u.intern_applied(class, &[bounds]);
    let elemtpt = l.type_tree(elem, Span::NONE);
    let elems = l.tpd.list(refs);
    let tpe = l.u.intern_applied(seq, &[elem]);
    let literal = l.tpd.node(Tree::SeqLiteral { elems, elemtpt }, Span::NONE, Some(tpe), None);
    l.positioned(literal)
}
