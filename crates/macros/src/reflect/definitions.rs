// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/core/Annotations.scala
//! The definitions of `quotes.reflect`: the annotations and trees of symbols, the bodies of
//! classes and the clauses of methods.

use super::decode::Expr;
use super::{Answer, Fallible};
use super::{Refusal, unsupported};
use crate::host::Host;
use tasty::SymbolId;
use typer::tpd::{Mark, TNodeId, Tree as T};

impl Host {
    /// The annotations of `s`, those of a subclass of `cls` if given (dotty's `Annotation.matches`);
    /// a member of a Java source has those the typer kept, a definition of the unit not typed yet
    /// too, last first as dotty lists them, a definition of a quote those read with it; `Any` and
    /// `Object` have none. Refused as `completed` refuses.
    pub fn annotations(&mut self, s: SymbolId, cls: Option<SymbolId>) -> Fallible<Vec<TNodeId>> {
        self.completed(s)?;
        let java = self.u.is_java_defined(s).then(|| self.typer.annotations.get(&s).cloned()).flatten();
        let java = java.or_else(|| self.made.quote_annotations.get(&s).cloned());
        let mut trees = match (java, self.definition(s)) {
            (Some(trees), _) => trees,
            (None, _) if self.u.symbol(s).tree.is_some() => {
                typer::unpickle::annotations(&mut self.u, &mut self.tpd, &mut self.names, s)?
            }
            (None, Some(_)) => {
                let mut trees = self.typer.annotations.get(&s).cloned().unwrap_or_default();
                let own = self.tpd.annotations(s).to_vec();
                let at: Vec<usize> = (0..trees.len()).filter(|&i| own.contains(&trees[i])).collect();
                for (&i, &a) in at.iter().zip(own.iter().rev()) {
                    trees[i] = a;
                }
                trees
            }
            (None, None) if self.is_constructor_proxy(s) => Vec::new(),
            (None, None) if self.u.definition_point(s).is_some() => {
                let written = self.typer.annotations.get(&s).cloned().unwrap_or_default();
                written.into_iter().rev().collect()
            }
            (None, None) => {
                let d = self.u.defn();
                let universal = |c: Option<SymbolId>| c.is_some_and(|c| [d.any, d.object].contains(&c));
                let owner = self.u.symbol(s).owner;
                return match cls {
                    _ if universal(Some(s)) => Ok(Vec::new()),
                    Some(_) if universal(owner) => Ok(Vec::new()),
                    _ => unsupported("the annotations of a symbol defined outside the unit"),
                };
            }
        };
        if let Some(cls) = cls {
            let any = self.u.defn().any;
            trees.retain(|&t| {
                let c = self.u.class_symbol(self.tpd.tpe(t));
                cls != any && c.is_some_and(|c| self.u.derives_from(c, cls))
            });
        }
        Ok(trees)
    }

    /// `Symbol.tree`: the definition of `s`, one made from its symbol if it has none, is defined
    /// in a macro argument, or is one dotty does not retain (`retainsDefTree`): without
    /// `-Yretain-trees`, a member of a class that is not inline, as `case class C` in an object,
    /// whose constructor's result is then `C`, not `Unit`. Refused as `completed` refuses.
    pub fn symbol_tree(&mut self, s: SymbolId) -> Fallible<Option<TNodeId>> {
        self.completed(s)?;
        if self.in_args(s) || !self.retains_definition(s) {
            return self.definition_from_symbol(s);
        }
        match self.definition(s) {
            None if self.settings.retain_trees && self.u.symbol(s).tree.is_some() => {
                Ok(Some(typer::unpickle::member_def(&mut self.u, &mut self.tpd, &mut self.names, s)?))
            }
            None => self.definition_from_symbol(s),
            t => Ok(t),
        }
    }

    /// Whether dotty keeps the definition tree of `s` (`retainsDefTree`): under `-Yretain-trees`,
    /// for a local definition, an inline one or one without an owner.
    fn retains_definition(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        let local = sym.owner.is_none_or(|o| self.u.symbol(o).kind.is_term());
        self.settings.retain_trees || local || sym.flags.has(tasty::tags::INLINE)
    }

    /// Determines `Symbol.docstring`: the raw doc comment of a symbol read from TASTy, none
    /// without `-Xread-docs`. Refuses a symbol defined in the unit, whose comment the parser
    /// drops, and one of a TASTy file without comments, which the frontend may have written.
    pub fn docstring(&mut self, s: SymbolId) -> Fallible<Option<String>> {
        if self.u.symbol(s).tree.is_none() {
            return unsupported("Symbol.docstring of a symbol not read from TASTy");
        }
        if !self.settings.read_docs {
            return Ok(None);
        }
        self.u.pickled_comment(s).ok_or(Refusal::gap("Symbol.docstring of a TASTy file without comments"))
    }

    pub fn class_body(&mut self, t: TNodeId) -> Fallible<Vec<TNodeId>> {
        let T::TypeDef { rhs, .. } = *self.tpd.tree(t) else { return Err(NO_CLASS) };
        let T::Template { body, .. } = *self.tpd.tree(rhs) else { return Err(NO_CLASS) };
        Ok(self.tpd.items(body).to_vec())
    }

    /// The number of clauses of method definition `t`, whether each is of types and its size,
    /// and the parameters.
    pub fn def_clauses(&mut self, t: TNodeId) -> Fallible<Vec<i32>> {
        let T::DefDef { paramss, .. } = *self.tpd.tree(t) else {
            return unsupported("DefDef.paramss of another tree");
        };
        let clauses: Vec<Vec<TNodeId>> =
            self.tpd.clause_items(paramss).iter().map(|&l| self.tpd.items(l).to_vec()).collect();
        let mut answer = vec![clauses.len() as i32];
        for c in &clauses {
            let is_type = c.first().is_some_and(|&p| matches!(self.tpd.tree(p), T::TypeDef { .. }));
            answer.extend([is_type as i32, c.len() as i32]);
        }
        answer.extend(clauses.into_iter().flatten().map(|p| self.add_tree(p) as i32));
        Ok(answer)
    }

    /// The constructor, self, number of parents, parents and body of class definition `t`, and
    /// its name.
    pub fn class_parts(&mut self, t: TNodeId) -> Answer {
        let T::TypeDef { name, rhs } = *self.tpd.tree(t) else { return Err(NO_CLASS) };
        let T::Template { constr, parents, self_, body } = *self.tpd.tree(rhs) else {
            return Err(NO_CLASS);
        };
        let (parents, body) = (self.tpd.items(parents).to_vec(), self.tpd.items(body).to_vec());
        let mut answer = vec![self.add_tree(constr) as i32, self_.map_or(-1, |s| self.add_tree(s) as i32)];
        answer.push(parents.len() as i32);
        answer.extend(parents.into_iter().chain(body).map(|p| self.add_tree(p) as i32));
        Ok((answer, Some(self.names.text(name.name).encode_utf16().collect())))
    }

    /// A copy of class definition `t` named `name` with the first `n` of `rest` as its parents,
    /// the others as its body.
    pub fn copy_class(
        &mut self,
        t: TNodeId,
        constr: TNodeId,
        self_: Option<TNodeId>,
        n: i32,
        rest: Vec<TNodeId>,
        name: String,
    ) -> Fallible<TNodeId> {
        let (parents, body) = rest.split_at_checked(n as usize).ok_or("ClassDef.copy without its parents")?;
        self.reflect().copy_class(t, (&name, constr, self_), parents, body)
    }

    pub fn set_definitions(&mut self, defs: Vec<Expr>) {
        self.definitions = Some(defs.into_iter().map(|d| d.number as u32).collect());
    }

    /// Finds the definition of `s` among the typer's trees (dotty's `Symbol.tree`), if it has one;
    /// one `definition_from_symbol` made is none.
    pub fn definition(&mut self, s: SymbolId) -> Option<TNodeId> {
        let definitions = self.tpd.definitions(s);
        definitions.into_iter().rev().find(|&d| !self.tpd.has_mark(d, Mark::MadeFromSymbol))
    }
}

const NO_CLASS: Refusal = Refusal::gap("ClassDef.body of another tree");
