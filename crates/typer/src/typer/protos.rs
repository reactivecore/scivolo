// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! What the context expects of a tree: a type, or an application to arguments not typed yet.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::NodeId;
use tasty::TypeId;

/// What the context expects of a tree (dotty's prototypes).
#[derive(Clone, Copy, Debug)]
pub enum Pt {
    Any,
    Type(TypeId),
    /// A function applied to the arguments of a `FunProto`, by its index in `Typer::protos`.
    Fun(usize),
    /// A polymorphic function applied to type arguments, by the index of its `PolyProto` in
    /// `Typer::poly_protos`.
    PolyFun(usize),
    /// The method of `m _`, to be eta-expanded (dotty's `AnyFunctionProto`).
    AnyFunction,
}

/// The arguments of an application, typed once when overloading needs their types, but for
/// functions left for the chosen alternative (dotty's `FunProto`).
#[derive(Clone)]
pub struct FunProto {
    pub args: Vec<NodeId>,
    pub ctx: Ctx,
    pub typed: Option<Vec<Option<TNodeId>>>,
    /// What the application's result is expected to be (dotty's `resultType`).
    pub pt: Pt,
    /// The member selected of the application's result and what is expected of it, as `by` of
    /// `f(1).by(2)` applied to `(2)`.
    pub member: Option<(syntax::names::Name, Pt)>,
    /// Whether an expected result type or selected member takes part in the applicability of
    /// alternatives, not only ignored (dotty's `deepenProto` of an `IgnoredProto`).
    pub deep: bool,
    /// The elements of an infix operation's tuple argument, until it is untupled.
    pub dual: Option<Vec<NodeId>>,
    /// Whether the arguments are a `using` clause.
    pub using: bool,
}

/// The type arguments of a type application, typed once when overloading needs their types, and
/// what the application is expected to be (dotty's `PolyProto`).
pub struct PolyProto {
    pub args: Vec<NodeId>,
    pub ctx: Ctx,
    pub pt: Pt,
    /// The member selected of the type application and what is expected of it, as `get` of
    /// `f[Int].get`.
    pub member: Option<(syntax::names::Name, Pt)>,
    pub typed: Option<Vec<TNodeId>>,
}

impl Typer<'_> {
    /// Enters the prototype of the function of type application `id`, to type arguments `args` and
    /// expected to be `pt`, with the member being selected of `id`: its index.
    pub fn poly_proto(&mut self, id: NodeId, args: Vec<NodeId>, pt: Pt, ctx: Ctx) -> usize {
        let member = self.selected_members.get(&id).map(|s| s.member);
        self.poly_protos.push(PolyProto { args, ctx, pt, member, typed: None });
        self.poly_protos.len() - 1
    }
}
