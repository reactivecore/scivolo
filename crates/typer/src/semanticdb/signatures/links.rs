// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/TypeOps.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala

use super::SignatureCase;
use crate::semanticdb::infos::{InfoContext, SymbolInformation, TypedParts, kind, symbol_signature};
use crate::semanticdb::proto::Message;
use crate::semanticdb::scopes::{Fake, FakeId, LinkMode, Linked};
use crate::semanticdb::types::{SemanticTypes, Unsupported};
use tasty::{Binder, NameId, TypeId};

/// The fields of a `Scope`.
const SYMLINKS: u32 = 1;
const HARDLINKS: u32 = 2;

impl SemanticTypes<'_> {
    /// Determines the symbol of term parameter `name` of type `tp` of method type `binder`: the
    /// one the document defines, else a registered fake one.
    pub fn term_param(&mut self, binder: Binder, name: NameId, tp: TypeId) -> Linked {
        match self.scopes.param_ref(binder, name) {
            Some(sym) => Linked::Real(sym),
            None => Linked::Fake(self.scopes.register(Fake::TermParam { owner: self.owner, name, tp })),
        }
    }

    /// Determines the symbol of type parameter `name` with bounds `tp` of polymorphic type
    /// `binder`: the one the document defines, else a registered fake one.
    pub fn type_param(&mut self, binder: Binder, name: NameId, tp: TypeId) -> Linked {
        match self.scopes.param_ref(binder, name) {
            Some(sym) => Linked::Real(sym),
            None => Linked::Fake(self.scopes.register(Fake::TypeParam { owner: self.owner, name, tp })),
        }
    }

    /// Lists `syms` in a scope, by name or by information as the link mode says (dotty's
    /// `sscope`).
    pub fn scope(&mut self, syms: &[Linked]) -> Result<Message, Unsupported> {
        let mut out = Message::default();
        for &s in syms {
            match self.link {
                LinkMode::Symlinks => out.string(SYMLINKS, &self.linked_name(s)),
                LinkMode::Hardlinks => out.message(HARDLINKS, &self.linked_info(s)?),
            }
        }
        Ok(out)
    }

    /// Lists the symbols named `names` in a scope by name unless there are none.
    pub fn symlinks_opt(&self, names: &[String]) -> Option<Message> {
        let mut out = Message::default();
        names.iter().for_each(|n| out.string(SYMLINKS, n));
        (!names.is_empty()).then_some(out)
    }

    /// Lists `syms` in a scope unless there are none (dotty's `sscopeOpt`).
    pub fn scope_opt(&mut self, syms: &[Linked]) -> Result<Option<Message>, Unsupported> {
        if syms.is_empty() { Ok(None) } else { self.scope(syms).map(Some) }
    }

    /// Lists `syms` in a scope unless there are none, in link mode `link` and the informations
    /// inside them too.
    pub fn scope_in(&mut self, syms: &[Linked], link: LinkMode) -> Result<Option<Message>, Unsupported> {
        let saved = std::mem::replace(&mut self.link, link);
        let out = self.scope_opt(syms);
        self.link = saved;
        out
    }

    /// Names symbol `s` (dotty's `symbolName` of a `SemanticSymbol`).
    pub fn linked_name(&mut self, s: Linked) -> String {
        match s {
            Linked::Real(sym) => self.names.name(self.u, sym, None),
            Linked::Fake(id) => self.scopes.name(self.u, self.names, id),
        }
    }

    /// Determines the name symbol `s` shows (dotty's `name` of a `SemanticSymbol`).
    pub fn linked_display_name(&self, s: Linked) -> String {
        match s {
            Linked::Real(sym) => self.u.symbol(sym).name.clone(),
            Linked::Fake(id) => self.scopes.fake(id).display_name(self.u),
        }
    }

    /// Encodes the information of symbol `s`: of a symbol of the compiler without what its
    /// definition tells, overridden members and annotations (dotty's `symbolInfo(Set.empty)`).
    fn linked_info(&mut self, s: Linked) -> Result<Message, Unsupported> {
        let sym = match s {
            Linked::Real(sym) => sym,
            Linked::Fake(id) => return self.fake_info(id),
        };
        let symbol = self.linked_name(s);
        let signature = symbol_signature(self, sym);
        let typed = TypedParts { signature, annotations: Vec::new() };
        let overridden = self.scopes.overridden(sym);
        let cx = InfoContext { kinds: Default::default(), primary: false, overridden, typed };
        Ok(SymbolInformation::of(self.u, self.names, sym, symbol, cx).message())
    }

    /// Encodes the information of fake symbol `id`: a wildcard as a type, a parameter as a
    /// parameter or type parameter, a refinement member by the case of its signature (dotty's
    /// `symbolInfo` of a `FakeSymbol`).
    fn fake_info(&mut self, id: FakeId) -> Result<Message, Unsupported> {
        Ok(self.fake_information(id)?.message())
    }

    /// Describes fake symbol `id` as `fake_info` encodes it.
    fn fake_information(&mut self, id: FakeId) -> Result<SymbolInformation, Unsupported> {
        let symbol = self.scopes.name(self.u, self.names, id);
        let fake = self.scopes.fake(id);
        let signature = self.signature(fake.owner(), fake.tp())?;
        let kind = match fake {
            Fake::Wildcard { .. } => kind::TYPE,
            Fake::TermParam { .. } => kind::PARAMETER,
            Fake::TypeParam { .. } => kind::TYPE_PARAMETER,
            Fake::Refinement { .. } => match SignatureCase::of(&signature) {
                Some(SignatureCase::Type) => kind::TYPE,
                Some(SignatureCase::Method) => kind::METHOD,
                Some(SignatureCase::Value) => kind::FIELD,
                _ => kind::UNKNOWN,
            },
        };
        let display_name = fake.display_name(self.u);
        Ok(SymbolInformation::fake(symbol, kind, display_name, signature))
    }

    /// Describes the fake symbols registered, each distinct information once, by symlinks
    /// (dotty's `fakeSymbols.map(_.symbolInfo(Set.empty))`).
    pub fn registered_fake_infos(&mut self) -> Vec<SymbolInformation> {
        let mut out = Vec::new();
        let mut seen: Vec<Vec<u8>> = Vec::new();
        self.link = LinkMode::Symlinks;
        for id in self.scopes.registered() {
            let Ok(info) = self.fake_information(id) else { continue };
            let bytes = info.message().into_bytes();
            if !seen.contains(&bytes) {
                seen.push(bytes);
                out.push(info);
            }
        }
        out
    }
}
