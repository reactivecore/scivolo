//! `llvm.{s,u}{add,sub,mul}.with.overflow` intrinsics as Cranelift instructions: their result
//! is a pair (value, overflowed) that `extract` takes apart.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::{InstBuilder, Value};
use nir::{GlobalId, Pool, Val, ValId};

/// The field of an overflow pair that method `g` of `LLVMIntrinsics.IntOverflow`/`LongOverflow`
/// returns, if it is `value` or `flag`.
fn accessed(pool: &Pool, g: GlobalId) -> Option<i32> {
    let owner = pool.top_name(g);
    if !owner.ends_with("LLVMIntrinsics$IntOverflow") && !owner.ends_with("LLVMIntrinsics$LongOverflow") {
        return None;
    }
    match pool.member_sig(g)? {
        s if s.starts_with("D5value") => Some(0),
        s if s.starts_with("D4flag") => Some(1),
        _ => None,
    }
}

/// Determines whether `g` is an accessor `overflow_accessor` translates.
pub fn is_accessor(pool: &Pool, g: GlobalId) -> bool {
    accessed(pool, g).is_some()
}

impl FnBuilder<'_, '_> {
    /// Computes the intrinsic `ptr` names into the pair of local `id`, if it is one of these.
    pub fn with_overflow(&mut self, id: u64, ptr: ValId, args: &[ValId]) -> R<bool> {
        let pool = &self.reach.world.pool;
        let Val::Global(g, _) = *pool.val(ptr) else { return Ok(false) };
        let Some(sig) = pool.member_sig(g) else { return Ok(false) };
        let Some(name) = sig.strip_prefix('C').map(|s| s.trim_start_matches(|c: char| c.is_ascii_digit()))
        else {
            return Ok(false);
        };
        let Some(op) = name.strip_prefix("llvm.").and_then(|n| n.split(".with.overflow.").next()) else {
            return Ok(false);
        };
        if !name.contains(".with.overflow.") || args.len() != 2 {
            return Ok(false);
        }
        let op = op.to_owned();
        let (l, r) = (self.val(args[0])?, self.val(args[1])?);
        let ins = self.b.ins();
        let (value, overflowed) = match op.as_str() {
            "sadd" => ins.sadd_overflow(l, r),
            "uadd" => ins.uadd_overflow(l, r),
            "ssub" => ins.ssub_overflow(l, r),
            "usub" => ins.usub_overflow(l, r),
            "smul" => ins.smul_overflow(l, r),
            "umul" => ins.umul_overflow(l, r),
            other => return Err(format!("intrinsic {other}.with.overflow")),
        };
        self.pairs.insert(id, vec![value, overflowed]);
        Ok(true)
    }

    /// A call of the accessor `value` or `flag` of `LLVMIntrinsics.IntOverflow`/`LongOverflow`
    /// on a pair: its part.
    pub fn overflow_accessor(&mut self, ptr: ValId, args: &[ValId]) -> R<Option<Value>> {
        let pool = &self.reach.world.pool;
        let Val::Global(g, _) = *pool.val(ptr) else { return Ok(None) };
        let Some(index) = accessed(pool, g) else { return Ok(None) };
        let [pair] = args else { return Ok(None) };
        self.extract(*pair, &[index]).map(Some)
    }
}
