// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The Scala arguments of a method JS calls from the JS arguments of a dispatcher or a JS
//! constructor (dotty's `Exported`, `FormalArgsRegistry`, `genScalaArg`, `genCallDefaultGetter`).

use super::{Gen, ir};
use lower::Result;
use names::{name_kinds, nme};
use sjsir::{
    BinaryOp, LocalIdent, LocalName, ParamDef, Position, Tree, TreeKind, TreeOrJsSpread, Type, Utf16String,
};
use tasty::{Erased, SymbolId};

/// The base of the locals of the fixed JS arguments.
pub const ARG: &str = "arg";
/// The base of the local of the JS rest argument.
const REST: &str = "rest";
/// The JS method of arrays copying a part of them.
const SLICE: &str = "slice";

/// A method JS calls (dotty's `Exported`): its parameters, each repeated or not, and the
/// default getters of those with a default argument.
pub struct Exported {
    pub sym: SymbolId,
    pub params: Vec<(Erased, bool)>,
    defaults: Vec<Option<SymbolId>>,
}

impl Exported {
    /// Describes method `m`, of default getters if it has defaults (dotty's `hasDefaultParams`), a
    /// constructor's in its companion object.
    pub fn of(g: &mut Gen, m: SymbolId) -> Result<Exported> {
        let repeated = g.repeated_params(m).into_iter().chain(std::iter::repeat(false));
        let params: Vec<(Erased, bool)> = g.l.u.erased_method(m).0.into_iter().zip(repeated).collect();
        let owner = g.l.u.symbol(m).owner.expect("a method's class");
        let ctor = g.l.u.is_constructor(m);
        let target = match ctor {
            true => g.l.u.companion_module(owner).and_then(|o| g.l.u.module_class(o)),
            false => Some(owner),
        };
        let bases = match ctor {
            true => vec![nme::CONSTRUCTOR.to_owned(), name_kinds::DEFAULT_GETTER_INIT.to_owned()],
            false => vec![g.l.u.symbol(m).name.clone()],
        };
        let decls = g.l.u.decls(m).unwrap_or_default();
        let has_defaults = decls.iter().any(|&p| g.l.u.symbol(p).flags.has(tasty::tags::HASDEFAULT));
        let mut defaults = Vec::new();
        for i in 0..params.len() {
            let getter = bases.iter().filter(|_| has_defaults).find_map(|base| {
                let name = format!("{base}{}{}", name_kinds::DEFAULT_GETTER, i + 1);
                g.l.u.decl(target?, name.as_str()).ok()?.first().copied()
            });
            defaults.push(getter);
        }
        Ok(Exported { sym: m, params, defaults })
    }

    /// Counts the arguments before the first with a default or repeated (dotty's `minArgc`).
    pub fn min_argc(&self) -> usize {
        (0..self.params.len())
            .find(|&i| self.defaults[i].is_some() || self.params[i].1)
            .unwrap_or(self.params.len())
    }

    pub fn has_repeated(&self) -> bool {
        self.params.last().is_some_and(|p| p.1)
    }

    /// Counts the parameters but a repeated one (dotty's `maxNonRepeatedArgc`).
    pub fn max_non_repeated(&self) -> usize {
        self.params.len() - usize::from(self.has_repeated())
    }

    /// Tells whether parameter `i` has a default argument (dotty's `hasDefaultAt`).
    pub fn has_default_at(&self, i: usize) -> bool {
        self.defaults.get(i).is_some_and(Option::is_some)
    }
}

/// The JS parameters of a dispatcher (dotty's `FormalArgsRegistry`).
pub struct Registry {
    pub fixed: Vec<LocalName>,
    pub rest: Option<LocalName>,
}

impl Gen<'_, '_> {
    /// Generates the JS parameters of a dispatcher to `exported` at `pos` (dotty's
    /// `genOverloadDispatch` of one alternative and `genFormalArgs`): one per argument it always
    /// takes, and a rest parameter for the others.
    pub fn formal_args(
        &mut self,
        alts: &[&Exported],
        pos: &Position,
    ) -> Result<(Vec<ParamDef>, Option<ParamDef>, Registry)> {
        let min_argc = alts.iter().map(|e| e.min_argc()).min().unwrap_or(0);
        let repeated = alts.iter().any(|e| e.has_repeated());
        let max_non_repeated = alts.iter().map(|e| e.max_non_repeated()).max().unwrap_or(0);
        let fixed: Vec<LocalName> =
            (0..min_argc).map(|_| ir(LocalName::new(self.locals.fresh(Some(ARG))))).collect::<Result<_>>()?;
        let rest = match max_non_repeated != min_argc || repeated {
            true => Some(ir(LocalName::new(self.locals.fresh(Some(REST))))?),
            false => None,
        };
        let params = fixed.iter().map(|n| any_param(n, pos)).collect();
        let rest_param = rest.as_ref().map(|n| any_param(n, pos));
        Ok((params, rest_param, Registry { fixed, rest }))
    }

    /// Generates the Scala argument `i` of `exported` from the JS arguments of `registry` (dotty's
    /// `genScalaArg`): the rest as a sequence for a repeated parameter, else the argument
    /// unboxed, the call of its default getter on the arguments `prev` if `undefined`.
    pub fn gen_scala_arg(
        &mut self,
        (exported, i): (&Exported, usize),
        registry: &Registry,
        prev: &[Tree],
        pos: &Position,
    ) -> Result<Tree> {
        let (erased, repeated) = exported.params[i].clone();
        let tree = |kind| Tree::new(kind, pos.clone());
        let rest = || {
            tree(TreeKind::VarRef { name: registry.rest.clone().expect("a rest parameter"), tpe: Type::Any })
        };
        let in_rest = i32::try_from(i.saturating_sub(registry.fixed.len())).expect("an argument index");
        if repeated {
            let mut arr = rest();
            if i != registry.fixed.len() {
                let method = Box::new(tree(TreeKind::StringLiteral(Utf16String::from(SLICE))));
                let args = vec![TreeOrJsSpread::Tree(tree(TreeKind::IntLiteral(in_rest)))];
                arr = tree(TreeKind::JsMethodApply { receiver: Box::new(arr), method, args });
            }
            return self.gen_js_array_to_var_args(arr, pos);
        }
        let arg = match registry.fixed.get(i) {
            Some(name) => tree(TreeKind::VarRef { name: name.clone(), tpe: Type::Any }),
            None => {
                let item = Box::new(tree(TreeKind::IntLiteral(in_rest)));
                tree(TreeKind::JsSelect { qualifier: Box::new(rest()), item })
            }
        };
        let unboxed = self.js_unbox(arg.clone(), &erased, syntax::ast::Span::NONE, pos.clone())?;
        let Some(getter) = exported.defaults[i] else { return Ok(unboxed) };

        let undefined = Box::new(tree(TreeKind::Undefined));
        let cond = tree(TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs: Box::new(arg), rhs: undefined });
        let default = self.call_default_getter(exported.sym, getter, prev, pos)?;
        let tpe = unboxed.tpe();
        Ok(tree(TreeKind::If {
            cond: Box::new(cond),
            thenp: Box::new(default),
            elsep: Box::new(unboxed),
            tpe,
        }))
    }

    /// Calls default getter `getter` of method `m` with the first of arguments `prev` it takes
    /// (dotty's `genCallDefaultGetter`): a constructor's on its companion object, `undefined` for a
    /// native JS one, a method's on `this`; a unit result followed by `undefined`.
    fn call_default_getter(
        &mut self,
        m: SymbolId,
        getter: SymbolId,
        prev: &[Tree],
        pos: &Position,
    ) -> Result<Tree> {
        let taken = self.l.u.erased_method(getter).0.len();
        let args = prev[..taken].to_vec();
        let module = self.l.u.symbol(getter).owner.expect("a default getter's object");
        let call = match self.l.u.is_constructor(m) {
            true if self.is_js_type(module) => Tree::new(TreeKind::Undefined, pos.clone()),
            true => {
                let receiver = self.load_module(module, pos.clone())?;
                self.apply_method(receiver, getter, args, pos)?
            }
            false => self.apply_static(getter, std::iter::once(js_this(pos)).chain(args).collect(), pos)?,
        };
        Ok(match call.tpe() {
            Type::Void => Tree::block(vec![call, Tree::new(TreeKind::Undefined, pos.clone())], pos.clone()),
            _ => call,
        })
    }
}

/// Builds parameter `name` of type `any` at `pos`.
pub fn any_param(name: &LocalName, pos: &Position) -> ParamDef {
    ParamDef {
        name: LocalIdent { name: name.clone(), pos: pos.clone() },
        original_name: None,
        ptpe: Type::Any,
        mutable: false,
        pos: pos.clone(),
    }
}

/// Builds `this` of a JS class, of type `any`.
pub fn js_this(pos: &Position) -> Tree {
    Tree::new(TreeKind::VarRef { name: LocalName::this(), tpe: Type::Any }, pos.clone())
}
