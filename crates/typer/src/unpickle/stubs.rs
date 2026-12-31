//! The bodies of a TASTy file's members that are not read: each replaced by a throw of the
//! reason it is refused.

use super::{Refusal, Unpickler};
use crate::defn::type_ref;
use crate::tpd::{Build, TNodeId, Tpd, Tree as T};
use names::tpnme;
use syntax::ast::constant::Constant;
use syntax::ast::{Span, TName};
use syntax::names::Names;
use tasty::{Kind, SymbolId, Type, Universe};

/// The class whose instance a refused body throws.
const INTERNAL_ERROR: &str = "java.lang.InternalError";

/// The prefix of the message a refused body throws, which the macro VM reports as a refusal.
pub const UNSUPPORTED_PREFIX: &str = "scivolo: unsupported: ";

/// The refusal of a selection of a member whose signature is not admitted.
const UNADMITTED_SIGNATURE: &str = "a member whose signature names a missing class";

/// A member whose body is replaced by a throw, or which is left out of its class.
#[derive(Clone, Copy, Debug)]
pub struct Stubbed {
    pub member: SymbolId,
    pub reason: Refusal,
}

/// The stubs of a whole file read so far.
#[derive(Default)]
pub struct Stubs {
    /// The members whose bodies are replaced by throws or which are left out.
    pub stubbed: Vec<Stubbed>,
    /// The member whose signature is not admitted that the body refused last selects.
    pub unadmitted: Option<SymbolId>,
}

impl Unpickler<'_> {
    /// Determines whether refused members of the tree read are replaced or left out: in a whole
    /// file, outside its quotes, whose code goes into the program that calls the macro.
    pub fn stubs_members(&self) -> bool {
        self.stubs.is_some() && self.level <= 0
    }

    /// `rhs`, the body of member `member` read, or a throw of its refusal if it is refused and
    /// `stubs_members`; refused as `rhs` is otherwise.
    pub fn body_or_stub(
        &mut self,
        member: SymbolId,
        rhs: Result<Option<TNodeId>, Refusal>,
    ) -> Result<Option<TNodeId>, Refusal> {
        let is_member = self.u.symbol(member).owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Class);
        match rhs {
            Err(reason) if is_member && self.stubs_members() => {
                let stubs = self.stubs.as_mut().expect("stubs");
                stubs.stubbed.push(Stubbed { member, reason });
                let selected = stubs.unadmitted.take().filter(|_| reason == UNADMITTED_SIGNATURE);
                let selected = selected.map(|s| format!(" {}", self.u.full_name(s))).unwrap_or_default();
                let full = self.u.full_name(member);
                let message = format!("{reason}{selected} ({full})");
                Ok(Some(throw_unsupported(self.u, self.tpd, self.names, &message)?))
            }
            rhs => rhs,
        }
    }

    /// Refuses, in a whole file, a selection of member `sym` whose signature is not admitted, as
    /// a call of `def f(c: javax.crypto.Cipher)` where javalib lacks the class, which reading
    /// the file of `sym` whole leaves out (`member_kept`).
    pub fn check_selected(&mut self, sym: SymbolId) -> Result<(), Refusal> {
        if self.stubs.is_none() || !matches!(self.u.symbol(sym).kind, Kind::Def | Kind::Val) {
            return Ok(());
        }
        let info = self.u.info(sym);
        if self.check(info).is_ok() {
            return Ok(());
        }
        self.stubs.as_mut().expect("stubs").unadmitted = Some(sym);
        Err(UNADMITTED_SIGNATURE)
    }
}

/// Builds `throw new java.lang.InternalError("scivolo: unsupported: <reason>")`, which the macro
/// VM reports as a refusal where it runs, also if a handler catches it.
pub fn throw_unsupported(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    reason: &str,
) -> Result<TNodeId, Refusal> {
    let class_of = |u: &mut Universe, full: &str| {
        let r = u.class_ref(full);
        u.class_symbol(r).ok_or("a class missing from the library")
    };
    let class = class_of(u, INTERNAL_ERROR)?;
    let string = u.defn().string;
    let ctor = u.decls_named(class, names::nme::CONSTRUCTOR).into_iter().find(|&c| {
        let info = u.info(c);
        let params = u.method(info).map(|m| m.param_types()).unwrap_or_default();
        let is_string = |u: &Universe, p| match u.type_ref(p) {
            Some((_, name)) => u.name(name) == tpnme::STRING,
            None => u.sym_of(p) == Some(string),
        };
        matches!(params[..], [p] if is_string(u, p))
    });
    let ctor = ctor.ok_or("java.lang.InternalError without a constructor of a String")?;

    let tpe = type_ref(u, class);
    let name = TName { name: names.intern("InternalError"), is_type: true };
    let tpt = tpd.node(T::Ident { name }, Span::NONE, Some(tpe), Some(class));
    let new = tpd.node(T::New { tpt }, Span::NONE, Some(tpe), None);
    let unit = class_of(u, crate::defn::UNIT)?;
    let throw = crate::special::throw_method(u);
    let throw_tpe = u.intern_type(Type::Sym(None, throw));
    let nothing = type_ref(u, u.defn().nothing);
    let mut b = Build::new(tpd, u, names, unit);
    let init = b.select(new, ctor, Span::NONE);
    let message = format!("{UNSUPPORTED_PREFIX}{reason}");
    let message = b.literal(Constant::String(message.encode_utf16().collect()), Span::NONE);
    let error = b.apply(init, &[message], tpe, Span::NONE);
    let fun = b.ident(throw, throw_tpe, Span::NONE);
    Ok(b.apply(fun, &[error], nothing, Span::NONE))
}
