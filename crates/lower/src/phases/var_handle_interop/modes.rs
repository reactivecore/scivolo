// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//! The access modes of `VarHandle` and the operations of `NativeVarHandle` they become
//! (nscplugin's `accessModes` and `operations`).

/// An operation of `NativeVarHandle`: the prefix of its typed methods, its constant in
/// `AccessOperation`, its operands besides the coordinate and whether it gives the variable's value.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Operation {
    pub prefix: &'static str,
    pub constant: &'static str,
    pub operands: usize,
    pub returns_value: bool,
}

const fn op(prefix: &'static str, constant: &'static str, operands: usize, returns_value: bool) -> Operation {
    Operation { prefix, constant, operands, returns_value }
}

pub const GET: Operation = op("get", "Get", 0, true);
const SET: Operation = op("set", "Set", 1, false);
const COMPARE: Operation = op("compare", "Compare", 2, false);
const WEAK_COMPARE: Operation = op("weakCompare", "WeakCompare", 2, false);
const COMPARE_EXCHANGE: Operation = op("compareExchange", "CompareExchange", 2, true);
const EXCHANGE: Operation = op("exchange", "Exchange", 1, true);
const ADD: Operation = op("add", "Add", 1, true);
const BITWISE: Operation = op("bitwise", "Bitwise", 1, true);

/// An access mode of `VarHandle`: its operation, its constant in `MemoryOrder` and, for a bitwise
/// one, in `BitwiseOperation`.
#[derive(Clone, Copy)]
pub struct AccessMode {
    pub operation: Operation,
    pub memory_order: &'static str,
    pub bitwise: Option<&'static str>,
}

const fn mode(operation: Operation, memory_order: &'static str) -> AccessMode {
    AccessMode { operation, memory_order, bitwise: None }
}

const fn bitwise(memory_order: &'static str, bitwise: &'static str) -> AccessMode {
    AccessMode { operation: BITWISE, memory_order, bitwise: Some(bitwise) }
}

/// The `BitwiseOperation` an access mode that is not bitwise passes to `invokeAdapted`.
pub const NO_BITWISE: &str = "Or";

/// The access methods of `VarHandle` by name.
pub const ACCESS_MODES: [(&str, AccessMode); 31] = [
    ("get", mode(GET, "Plain")),
    ("getOpaque", mode(GET, "Plain")),
    ("getVolatile", mode(GET, "Volatile")),
    ("getAcquire", mode(GET, "Acquire")),
    ("set", mode(SET, "Plain")),
    ("setOpaque", mode(SET, "Plain")),
    ("setVolatile", mode(SET, "Volatile")),
    ("setRelease", mode(SET, "Release")),
    ("compareAndSet", mode(COMPARE, "Volatile")),
    ("weakCompareAndSet", mode(WEAK_COMPARE, "Volatile")),
    ("weakCompareAndSetPlain", mode(WEAK_COMPARE, "Plain")),
    ("weakCompareAndSetAcquire", mode(WEAK_COMPARE, "Acquire")),
    ("weakCompareAndSetRelease", mode(WEAK_COMPARE, "Release")),
    ("compareAndExchange", mode(COMPARE_EXCHANGE, "Volatile")),
    ("compareAndExchangeAcquire", mode(COMPARE_EXCHANGE, "Acquire")),
    ("compareAndExchangeRelease", mode(COMPARE_EXCHANGE, "Release")),
    ("getAndSet", mode(EXCHANGE, "Volatile")),
    ("getAndSetAcquire", mode(EXCHANGE, "Acquire")),
    ("getAndSetRelease", mode(EXCHANGE, "Release")),
    ("getAndAdd", mode(ADD, "Volatile")),
    ("getAndAddAcquire", mode(ADD, "Acquire")),
    ("getAndAddRelease", mode(ADD, "Release")),
    ("getAndBitwiseOr", bitwise("Volatile", "Or")),
    ("getAndBitwiseOrAcquire", bitwise("Acquire", "Or")),
    ("getAndBitwiseOrRelease", bitwise("Release", "Or")),
    ("getAndBitwiseAnd", bitwise("Volatile", "And")),
    ("getAndBitwiseAndAcquire", bitwise("Acquire", "And")),
    ("getAndBitwiseAndRelease", bitwise("Release", "And")),
    ("getAndBitwiseXor", bitwise("Volatile", "Xor")),
    ("getAndBitwiseXorAcquire", bitwise("Acquire", "Xor")),
    ("getAndBitwiseXorRelease", bitwise("Release", "Xor")),
];

/// The access mode of `VarHandle` method `name`.
pub fn access_mode(name: &str) -> Option<AccessMode> {
    ACCESS_MODES.iter().find(|&&(n, _)| n == name).map(|&(_, m)| m)
}
