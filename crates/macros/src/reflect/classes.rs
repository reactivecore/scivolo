// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The classes macros make: `Symbol.newClass`, `ClassDef.apply`, `TypeIdent` and `New`.

use super::package_values::Seen;
use super::{Fallible, unsupported};
use crate::host::Host;
use names::nme;
use tasty::tags::PRIVATE;
use tasty::{Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// `owner`, the splice's owner for the macro's and the root for the empty package.
    pub fn made_owner(&mut self, owner: SymbolId) -> SymbolId {
        match owner {
            _ if owner == self.macro_owner() => self.owner,
            _ if self.made.empty_package == Some(owner) => self.u.root(),
            _ => owner,
        }
    }

    pub fn new_class(&mut self, owner: SymbolId, flags: u64, name: String) -> Fallible<SymbolId> {
        let owner = self.made_owner(owner);
        self.reflect().new_class(owner, &name, flags)
    }

    /// The module and the module class of a new object.
    pub fn new_module(&mut self, owner: SymbolId, name: String) -> [SymbolId; 2] {
        let owner = self.made_owner(owner);
        let (module, class) = self.reflect().new_module(owner, &name);
        [module, class]
    }

    pub fn class_parents(&mut self, cls: SymbolId, parents: Vec<TypeId>) -> Fallible<()> {
        self.reflect().class_parents(cls, parents)
    }

    /// Gives `cls` the self type `self_type` (`Symbol.newClass(.., selfType = Some(..))`).
    pub fn class_self_type(&mut self, cls: SymbolId, self_type: TypeId) {
        self.u.set_self_type(cls, self_type);
    }

    /// Gives `cls` the annotations `annots` (`Symbol.newClass(.., clsAnnotations = ..)`).
    pub fn class_annotations(&mut self, cls: SymbolId, annots: Vec<TNodeId>) -> Fallible<()> {
        for annot in annots {
            let tpe = self.tpd.tpe(annot);
            let class = self.u.class_symbol(tpe).ok_or("Symbol.newClass with an annotation of no class")?;
            self.u.annotate(cls, class);
            self.tpd.annotate(cls, annot);
            self.typer.annotations.entry(cls).or_default().push(annot);
            self.made.annotations.entry(cls).or_default().push(annot);
        }
        Ok(())
    }

    /// Gives `cls` a constructor of type `info`, and answers the sizes of its clauses.
    pub fn class_constructor(&mut self, cls: SymbolId, info: TypeId) -> Fallible<Vec<i32>> {
        let (ctor, clauses) = self.reflect().class_constructor(cls, info)?;
        let sizes = clauses.iter().map(|c| c.len() as i32).collect();
        self.made_params.insert(ctor, clauses);
        Ok(sizes)
    }

    pub fn enter_decls(&mut self, cls: SymbolId, decls: Vec<SymbolId>) -> Fallible<()> {
        self.reflect().enter_decls(cls, &decls)
    }

    /// The definition of class `cls` with the first `n` of `trees` as its parents, the others as
    /// its body.
    pub fn class_def(&mut self, cls: SymbolId, n: i32, trees: Vec<TNodeId>) -> Fallible<TNodeId> {
        let (parents, body) =
            trees.split_at_checked(n as usize).ok_or("ClassDef.apply without its parents")?;
        let ctor = self.u.decl(cls, nme::CONSTRUCTOR).ok().and_then(|c| c.first().copied());
        let params = ctor.and_then(|c| self.made_params.get(&c)).cloned();
        let params = params.ok_or("ClassDef.apply of a class Symbol.newClass did not make")?;
        self.reflect().class_def(cls, (&params, parents), body)
    }

    pub fn type_ident(&mut self, s: SymbolId) -> Fallible<TNodeId> {
        self.reflect().type_ident(s)
    }

    /// `Applied(tpt, args)`.
    pub fn applied(&mut self, tpt: TNodeId, args: Vec<TNodeId>) -> Fallible<TNodeId> {
        let targs = args.iter().map(|&a| self.tpd.tpe(a)).collect();
        let tycon = self.tpd.tpe(tpt);
        let tpe = self.applied_to(tycon, targs)?;
        let args = self.tpd.list(&args);
        Ok(self.tpd.node(T::AppliedTypeTree { tpt, args }, self.expansion, Some(tpe), None))
    }

    pub fn this(&mut self, cls: SymbolId) -> Fallible<TNodeId> {
        if !self.u.is_class(cls) {
            return unsupported("This.apply of a symbol other than a class");
        }
        let (tpe, span) = (self.reflect().symbol_ref(cls), self.expansion);
        Ok(self.reflect().build()?.this(tpe, span))
    }

    /// Finds the field named `name` of the class `lookup_class` gives for `s` (dotty's
    /// `fieldMember`, as for a parameter `in: A` of value class `A` or an alias of `A`), the
    /// first value among the members `members_by_name` merges, else the constructor proxy of its
    /// member class `name`; as `package_field_member` of a package; none for other symbols;
    /// refused as `completed` and `lookup_class` refuse.
    pub fn field_member(&mut self, s: SymbolId, name: String) -> Fallible<Option<Seen>> {
        self.completed(s)?;
        if self.u.symbol(s).kind == Kind::Package {
            return self.package_field_member(s, &name);
        }
        let Some(c) = self.lookup_class(s)? else { return Ok(None) };
        let mut fields = self.members_by_name(c, &name, false)?;
        fields.retain(|&m| matches!(self.u.symbol(m).kind, Kind::Val | Kind::Param));
        let field = match fields.first() {
            Some(&f) => Some(f),
            None => {
                let classes = self.u.member_where(c, &name, |u, m| u.is_class(m) && !u.is_module_class(m));
                classes.first().and_then(|&k| self.reflect().constructor_proxy(k))
            }
        };
        Ok(field.map(|sym| Seen { sym, package_value: false }))
    }

    /// The declaration of `cls` that overrides method `m`; refused as `completed` refuses where
    /// `cls` has a term of `m`'s name, whose type dotty matches with `m`'s.
    pub fn overriding_symbol(&mut self, m: SymbolId, cls: SymbolId) -> Fallible<Option<SymbolId>> {
        let name = self.u.symbol(m).name.clone();
        let decls = self.u.decls_named(cls, &name);
        if decls.iter().any(|&d| self.u.symbol(d).kind.is_term()) {
            self.completed(m)?;
            for &d in [m].iter().chain(&decls) {
                self.known(d)?;
                let info = self.u.info(d);
                self.known_erasure(info)?;
            }
        }
        let sig = self.u.method_signature(m);
        Ok(decls.into_iter().find(|&d| d != m && sig.is_some() && self.u.method_signature(d) == sig))
    }

    /// The members of the base classes of the owner of `m` that `m` overrides, nearest first;
    /// none for a constructor, a private member or a member of no class (dotty's
    /// `allOverriddenSymbols`); refused as `completed` refuses where a base class has a term of
    /// `m`'s name, whose type dotty matches with `m`'s.
    pub fn all_overridden_symbols(&mut self, m: SymbolId) -> Fallible<Vec<SymbolId>> {
        let Some(owner) = self.u.symbol(m).owner.filter(|&o| self.u.symbol(o).kind == Kind::Class) else {
            return Ok(Vec::new());
        };
        if self.u.is_constructor(m) || self.u.symbol(m).flags.has(PRIVATE) {
            return Ok(Vec::new());
        }
        self.known(owner)?;
        let site = self.u.this_type(owner);
        let name = self.u.symbol(m).name.clone();
        let is_type = self.u.is_type_symbol(m);
        let mut found = Vec::new();
        for base in self.u.linearization(owner).into_iter().skip(1) {
            let decls = self.u.decls_named(base, &name);
            let candidates: Vec<SymbolId> = decls
                .into_iter()
                .filter(|&d| self.u.is_type_symbol(d) == is_type && !self.u.symbol(d).flags.has(PRIVATE))
                .collect();
            if !is_type && !candidates.is_empty() {
                self.completed(m)?;
                self.known_all(&candidates)?;
            }
            found.extend(candidates.into_iter().find(|&d| is_type || self.u.info_matches(site, m, d)));
        }
        Ok(found)
    }

    pub fn new_(&mut self, tpt: TNodeId) -> TNodeId {
        self.reflect().new_(tpt)
    }
}
