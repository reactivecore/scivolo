//! The bodies of a TASTy file's members that are not read: each replaced by a throw of the
//! reason it is refused.

use super::{Refusal, Unpickler};
use crate::defn::type_ref;
use crate::tpd::{Build, TNodeId, Tpd, Tree as T};
use syntax::ast::constant::Constant;
use syntax::ast::{Span, TName};
use syntax::names::Names;
use tasty::{Kind, SymbolId, Type, Universe};

/// The class whose instance a refused body throws.
const INTERNAL_ERROR: &str = "java.lang.InternalError";

/// The prefix of the message a refused body throws, which the macro VM reports as a refusal.
pub const UNSUPPORTED_PREFIX: &str = "scivolo: unsupported: ";

/// A member whose body is replaced by a throw.
#[derive(Clone, Copy, Debug)]
pub struct Stubbed {
    pub member: SymbolId,
    pub reason: Refusal,
}

impl Unpickler<'_> {
    /// `rhs`, the body of member `member` read, or a throw of its refusal if it is refused and
    /// a whole file is read; refused as `rhs` is otherwise.
    pub fn body_or_stub(
        &mut self,
        member: SymbolId,
        rhs: Result<Option<TNodeId>, Refusal>,
    ) -> Result<Option<TNodeId>, Refusal> {
        let is_member = self.u.symbol(member).owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Class);
        match rhs {
            Err(reason) if is_member && self.stubs.is_some() => {
                self.stubs.as_mut().expect("stubs").push(Stubbed { member, reason });
                let full = self.u.full_name(member);
                Ok(Some(throw_unsupported(self.u, self.tpd, self.names, &format!("{reason} ({full})"))?))
            }
            rhs => rhs,
        }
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
            Some((_, name)) => u.name(name) == "String",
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
