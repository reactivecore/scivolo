//! One method's instructions on their way into another body: its locals and labels get fresh
//! numbers, its copies and the parameters of an inlined method the values they stand for.

use nir::{Inst, Local, Next, Param, Pool, Type, TypeId, Val, ValId};
use rustc_hash::FxHashMap;

/// Numbers the locals and labels of the body being built.
#[derive(Default)]
pub struct Fresh(u64);

impl Fresh {
    pub fn local(&mut self) -> Local {
        self.0 += 1;
        Local(self.0)
    }
}

/// What a local of the method is in the body being built.
#[derive(Clone, Copy)]
enum Bound {
    Renamed(Local),
    Value(ValId),
}

/// The values and labels of one method's instructions in the body being built.
pub struct Frame {
    locals: FxHashMap<u64, Bound>,
    labels: FxHashMap<u64, Local>,
    /// Where an instruction without a handler of its own throws to: the handler of the call this
    /// method is inlined at.
    unwind: Next,
}

impl Frame {
    pub fn new(unwind: Next) -> Self {
        Frame { locals: FxHashMap::default(), labels: FxHashMap::default(), unwind }
    }

    /// Lets local `l` stand for `v`.
    pub fn bind(&mut self, l: Local, v: ValId) {
        self.locals.insert(l.0, Bound::Value(v));
    }

    /// Lets local `l` be local `new` of the body being built.
    pub fn rename(&mut self, l: Local, new: Local) {
        self.locals.insert(l.0, Bound::Renamed(new));
    }

    pub fn label(&mut self, fresh: &mut Fresh, l: Local) -> Local {
        *self.labels.entry(l.0).or_insert_with(|| fresh.local())
    }

    fn param(&mut self, fresh: &mut Fresh, p: &Param) -> Param {
        let id = fresh.local();
        self.rename(p.id, id);
        Param { id, ty: p.ty }
    }

    pub fn params(&mut self, fresh: &mut Fresh, params: &[Param]) -> Vec<Param> {
        params.iter().map(|p| self.param(fresh, p)).collect()
    }

    /// The value `v` is in the body being built. A local not defined before belongs to code that
    /// cannot be reached and gets a number of its own.
    pub fn val(&mut self, pool: &mut Pool, fresh: &mut Fresh, v: ValId) -> ValId {
        let renamed = match pool.val(v).clone() {
            Val::Local(l, ty) => {
                match *self.locals.entry(l.0).or_insert_with(|| Bound::Renamed(fresh.local())) {
                    Bound::Value(v) => return v,
                    Bound::Renamed(new) => Val::Local(new, ty),
                }
            }
            Val::StructValue(vs) => Val::StructValue(self.vals(pool, fresh, &vs)),
            Val::ArrayValue(ty, vs) => Val::ArrayValue(ty, self.vals(pool, fresh, &vs)),
            Val::Const(inner) => Val::Const(self.val(pool, fresh, inner)),
            _ => return v,
        };
        ValId(pool.vals.intern(renamed))
    }

    fn vals(&mut self, pool: &mut Pool, fresh: &mut Fresh, vs: &[ValId]) -> Vec<ValId> {
        vs.iter().map(|&v| self.val(pool, fresh, v)).collect()
    }

    fn next(&mut self, pool: &mut Pool, fresh: &mut Fresh, n: &Next) -> Next {
        match n {
            Next::None => Next::None,
            Next::Unwind(p, to) => {
                let p = self.param(fresh, p);
                Next::Unwind(p, Box::new(self.next(pool, fresh, to)))
            }
            Next::Case(v, to) => {
                let v = self.val(pool, fresh, *v);
                Next::Case(v, Box::new(self.next(pool, fresh, to)))
            }
            Next::Label(l, args) => Next::Label(self.label(fresh, *l), self.vals(pool, fresh, args)),
        }
    }

    /// Where an instruction with handler `n` throws to: its own handler, else the call's.
    pub fn handler(&mut self, pool: &mut Pool, fresh: &mut Fresh, n: &Next) -> Next {
        match n {
            Next::None => self.unwind.clone(),
            n => self.next(pool, fresh, n),
        }
    }

    /// The end of a block, `inst`, in the body being built.
    pub fn terminator(&mut self, pool: &mut Pool, fresh: &mut Fresh, inst: &Inst) -> Inst {
        match inst {
            Inst::Jump(n) => Inst::Jump(self.next(pool, fresh, n)),
            Inst::If(c, t, e) => {
                let c = self.val(pool, fresh, *c);
                Inst::If(c, self.next(pool, fresh, t), self.next(pool, fresh, e))
            }
            Inst::Switch(v, default, cases) => {
                let v = self.val(pool, fresh, *v);
                let default = self.next(pool, fresh, default);
                Inst::Switch(v, default, cases.iter().map(|c| self.next(pool, fresh, c)).collect())
            }
            Inst::Throw(v, n) => {
                let v = self.val(pool, fresh, *v);
                Inst::Throw(v, self.handler(pool, fresh, n))
            }
            Inst::Unreachable(n) => Inst::Unreachable(self.handler(pool, fresh, n)),
            Inst::Ret(v) => Inst::Ret(self.val(pool, fresh, *v)),
            Inst::Label(..) | Inst::Let { .. } | Inst::LinktimeIf(..) => unreachable!("no end of a block"),
        }
    }
}

/// Determines whether `v` can stand where a value of type `ty` is expected without the conversion
/// the translation makes for arguments, which `unit` as an object and a value of type `Nothing`
/// need.
pub fn fits(pool: &Pool, v: ValId, ty: TypeId) -> bool {
    let expected = pool.ty(ty);
    let object = |t: &Type| matches!(t, Type::Ref { .. } | Type::Array { .. } | Type::Null);
    let of = |found: &Type| {
        let aggregate = matches!(expected, Type::StructValue(_) | Type::ArrayValue(..) | Type::Nothing);
        (object(found) && object(expected)) || (!aggregate && found == expected)
    };
    match pool.val(v) {
        Val::Local(_, t) | Val::Zero(t) => of(pool.ty(*t)),
        Val::Null | Val::String(_) | Val::ClassOf(_) => object(expected),
        Val::True | Val::False => of(&Type::Bool),
        Val::Unit => of(&Type::Unit),
        Val::Char(_) => of(&Type::Char),
        Val::Byte(_) => of(&Type::Byte),
        Val::Short(_) => of(&Type::Short),
        Val::Int(_) => of(&Type::Int),
        Val::Long(_) => of(&Type::Long),
        Val::Float(_) => of(&Type::Float),
        Val::Double(_) => of(&Type::Double),
        Val::Size(_) => of(&Type::Size),
        _ => false,
    }
}
