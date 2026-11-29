// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeSkelBuilder.scala
//! The state of the method being generated: its code, locals, labels and pending cleanups.

use classfile::{Code, Label, Pool};
use std::collections::HashSet;
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// Where the value of a tree goes (dotty's `LoadDestination`): on the stack, to a label,
/// returned from the method or thrown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dest {
    Fall,
    Jump(Label),
    Return,
    /// Thrown; whether the thrown expression is of type `Nothing`.
    Throw(bool),
}

/// A value on the stack: that of a tree, or one of a descriptor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operand {
    Of(TNodeId),
    Desc(&'static str),
}

/// The code of the method being generated and the slots of its parameters and locals.
pub struct Body<'p> {
    pub code: Code,
    pub pool: &'p mut Pool,
    /// The class whose `this` is slot 0, none in a static method.
    pub this_class: Option<String>,
    /// The object whose `MODULE$` stands for `this` in its `<clinit>`.
    pub module: Option<String>,
    /// The parameters and locals: symbol, slot and descriptor.
    pub locals: Vec<(SymbolId, u16, String)>,
    /// The enclosing labeled blocks: label, destination and the slots of the value.
    pub labels: Vec<(SymbolId, Dest, i32)>,
    /// The method and the descriptor of its result.
    pub method: Option<SymbolId>,
    pub result: String,
    /// The cleanups of the enclosing `finally` and `synchronized` blocks, innermost last.
    pub cleanups: Vec<Label>,
    /// The slot of the value a `return` within a cleanup's range leaves.
    pub early_return: Option<u16>,
    /// Whether a `return` jumped to a cleanup not yet generated.
    pub emit_cleanup: bool,
    /// The values known on the stack, bottom first: the depth each starts at, its slots and what
    /// it is (dotty's `stack`).
    pub operands: Vec<(i32, i32, Operand)>,
    /// The function of the call, or the cast, whose `Nothing$` value is thrown or returned as it is.
    pub sent_phantom: Option<TNodeId>,
    /// The calls (by function), casts, local values and `if`s whose `Null$` value is expected as it
    /// is.
    pub null_values: HashSet<TNodeId>,
    /// The labeled blocks being generated whose `Null$` value is adapted after their end.
    pub null_labels: Vec<SymbolId>,
    /// The ends of the labeled blocks being generated of type `Nothing`.
    pub nothing_ends: Vec<Label>,
    /// The tree being generated that its context takes without a cast to its array type: the
    /// operand of a cast to an array type, or a value taken as an `Object`.
    pub uncast_array: Option<TNodeId>,
}

impl<'p> Body<'p> {
    /// A static method's body if `module` is given (an object's `<clinit>`), else that of a method
    /// whose parameters start at slot `first`.
    pub fn new(pool: &'p mut Pool, module: Option<&str>, first: u16) -> Body<'p> {
        Body {
            code: Code::new(first),
            pool,
            this_class: None,
            module: module.map(str::to_owned),
            locals: Vec::new(),
            labels: Vec::new(),
            method: None,
            result: "V".into(),
            cleanups: Vec::new(),
            early_return: None,
            emit_cleanup: false,
            operands: Vec::new(),
            sent_phantom: None,
            null_values: HashSet::new(),
            null_labels: Vec::new(),
            nothing_ends: Vec::new(),
            uncast_array: None,
        }
    }

    /// Records value `o` of `slots` slots starting at stack depth `at`, and forgets those recorded
    /// at or above it.
    pub fn operand(&mut self, at: i32, slots: i32, o: Operand) {
        self.forget(at);
        if slots > 0 && self.code.live() {
            self.operands.push((at, slots, o));
        }
    }

    /// Records a value of one slot and descriptor `desc` about to be pushed.
    pub fn push(&mut self, desc: &'static str) {
        self.operand(self.code.stack(), 1, Operand::Desc(desc));
    }

    /// Forgets the values recorded at stack depth `at` or above.
    pub fn forget(&mut self, at: i32) {
        let keep = self.operands.iter().take_while(|o| o.0 < at).count();
        self.operands.truncate(keep);
    }

    /// The values on the stack, bottom first, if each is recorded.
    pub fn known_operands(&self) -> Option<Vec<(i32, Operand)>> {
        let mut at = 0;
        let mut out = Vec::new();
        for &(start, slots, tree) in self.operands.iter().take_while(|o| o.0 < self.code.stack()) {
            (start == at).then_some(())?;
            at += slots;
            out.push((slots, tree));
        }
        (at == self.code.stack()).then_some(out)
    }

    /// Binds `params` to the parameters of method descriptor `desc` after the first `skip` and
    /// takes its result; false if their numbers differ.
    pub fn bind_params(&mut self, params: &[SymbolId], desc: &str, skip: usize) -> bool {
        let (descs, result) = classfile::split_method(desc);
        if params.len() + skip != descs.len() {
            return false;
        }
        for (&p, d) in params.iter().zip(&descs[skip..]) {
            self.bind(p, (*d).to_owned());
        }
        self.result = result.to_owned();
        true
    }

    /// A slot for local `s` of descriptor `desc`.
    pub fn bind(&mut self, s: SymbolId, desc: String) -> u16 {
        let slot = self.temp(&desc);
        self.locals.push((s, slot, desc));
        slot
    }

    /// The slot of local `s`, a new one of descriptor `desc` the first time (dotty's
    /// `getOrMakeLocal`).
    pub fn local(&mut self, s: SymbolId, desc: String) -> u16 {
        match self.locals.iter().find(|l| l.0 == s) {
            Some(&(_, slot, _)) => slot,
            None => self.bind(s, desc),
        }
    }

    /// A new slot for a value of descriptor `desc` without a symbol.
    pub fn temp(&mut self, desc: &str) -> u16 {
        let slot = self.code.max_locals;
        self.code.max_locals += classfile::value_slots(desc) as u16;
        slot
    }
}
