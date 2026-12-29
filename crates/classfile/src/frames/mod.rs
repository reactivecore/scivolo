//! Stack map frames by a dataflow over a method's code (ASM's `COMPUTE_FRAMES`).

mod encode;
mod execute;
mod flow;
mod lattice;

pub use lattice::Lub;

use crate::{Code, Pool};
use execute::execute;
pub use flow::length;
use flow::{is_store, live_ranges, targets};
use lattice::{Frame, VType};

/// A method's class, internal name, and its static flag, name and descriptor.
pub struct Method<'a> {
    pub class: &'a str,
    pub is_static: bool,
    pub name: &'a str,
    pub descriptor: &'a str,
}

/// The frames entering the basic blocks starting at `starts`, and the blocks still to run.
struct Flow<'s> {
    starts: &'s [usize],
    ins: Vec<Option<Frame>>,
    work: Vec<usize>,
}

impl Flow<'_> {
    /// Merges `f` into the frame entering the block at offset `at`.
    fn reach(&mut self, at: usize, f: &Frame, lub: &mut Lub) -> Result<(), String> {
        let i = self.starts.binary_search(&at).map_err(|_| "a jump into an instruction")?;
        match &mut self.ins[i] {
            Some(into) => {
                if into.merge(f, lub)? {
                    self.work.push(i)
                }
            }
            none => {
                *none = Some(f.clone());
                self.work.push(i)
            }
        }
        Ok(())
    }
}

/// The body of the `StackMapTable` of `code`, none if it needs no frames; sets its exception
/// table and the stack size its reachable code needs (ASM's `computeAllFrames`). Unreachable code
/// becomes `nop`s ending in `athrow` per block, outside the protected ranges, whose jumps up to the
/// next label need no frame at their targets; with a protected range, each store of a local ends a
/// block (ASM's `visitVarInsn`).
pub fn stack_map(
    code: &mut Code,
    pool: &mut Pool,
    m: &Method,
    lub: &mut Lub,
) -> Result<Option<Vec<u8>>, String> {
    let bytes = &code.bytes;
    if bytes.is_empty() {
        return Err("no code".into());
    }
    let handlers = code.handler_offsets().ok_or("a protected range with a label never placed")?;
    let mut starts = vec![0];
    let mut jumped: Vec<usize> = handlers.iter().map(|h| h[2]).collect();
    starts.extend(&jumped);
    starts.extend(handlers.iter().flat_map(|h| [h[0], h[1]]));
    starts.extend(code.line_offsets());
    starts.extend(code.label_offsets());
    let mut at = 0;
    while at < bytes.len() {
        starts.extend(targets(bytes, at));
        at += length(bytes, at);
    }
    sorted_set(&mut starts);
    let labels = starts.clone();
    let (mut at, mut in_block) = (0, true);
    while at < bytes.len() {
        in_block |= labels.binary_search(&at).is_ok();
        let next = at + length(bytes, at);
        let ends = matches!(bytes[at], 0xa7 | 0xaa | 0xab | 0xac..=0xb1 | 0xbf | 0xc8);
        let store = !handlers.is_empty() && is_store(bytes, at);
        let to = targets(bytes, at);
        if in_block && (ends || !to.is_empty()) || store {
            starts.push(next);
        }
        if in_block {
            jumped.extend(to);
        }
        in_block = in_block && !ends || store;
        at = next;
    }
    sorted_set(&mut jumped);
    sorted_set(&mut starts);
    starts.retain(|&s| s < bytes.len());
    let catches: Vec<VType> = handlers
        .iter()
        .map(|h| {
            VType::Object(if h[3] == 0 { "java/lang/Throwable".into() } else { pool.class_name(h[3] as u16) })
        })
        .collect();
    let initial = Frame::initial(m.class, m.is_static, m.name, m.descriptor, code.max_locals.into());
    let mut flow = Flow { starts: &starts, ins: vec![None; starts.len()], work: vec![0] };
    flow.ins[0] = Some(initial.clone());
    let mut max_stack = 0;
    while let Some(b) = flow.work.pop() {
        let mut f = flow.ins[b].clone().expect("a frame at a block on the work list");
        let end = starts.get(b + 1).copied().unwrap_or(bytes.len());
        let (mut at, mut last) = (starts[b], starts[b]);
        max_stack = max_stack.max(f.stack.len());
        while at < end {
            last = at;
            for (h, catch) in handlers.iter().zip(&catches).filter(|(h, _)| (h[0]..h[1]).contains(&at)) {
                let thrown = Frame { locals: f.locals.clone(), stack: vec![catch.clone()] };
                flow.reach(h[2], &thrown, lub)?;
            }
            execute(&mut f, bytes, at, pool, m.class)?;
            max_stack = max_stack.max(f.stack.len());
            at += length(bytes, at);
        }
        let falls = !matches!(bytes[last], 0xa7 | 0xaa..=0xb1 | 0xbf | 0xc8) && end < bytes.len();
        for s in targets(bytes, last).into_iter().chain(falls.then_some(end)) {
            flow.reach(s, &f, lub)?;
        }
    }
    let (mut frames, mut dead) = (Vec::new(), Vec::new());
    for (i, &start) in starts.iter().enumerate() {
        match flow.ins[i].take() {
            Some(f) if jumped.binary_search(&start).is_ok() => frames.push((start, f)),
            Some(_) => {}
            None => {
                let end = starts.get(i + 1).copied().unwrap_or(code.bytes.len());
                code.bytes[start..end].fill(0x00);
                code.bytes[end - 1] = 0xbf;
                max_stack = max_stack.max(1);
                dead.push((start, end));
                let throwable = VType::Object("java/lang/Throwable".into());
                frames.push((start, Frame { locals: Vec::new(), stack: vec![throwable] }));
            }
        }
    }
    code.max_stack = u16::try_from(max_stack).map_err(|_| "a stack of more than 65535 slots")?;
    code.exceptions = live_ranges(&handlers, &dead);
    Ok((!frames.is_empty()).then(|| encode::stack_map_table(&frames, &initial, pool)))
}

/// Sorts `v` and removes its duplicates.
fn sorted_set(v: &mut Vec<usize>) {
    v.sort_unstable();
    v.dedup();
}

#[cfg(test)]
mod tests {
    use super::{Method, stack_map};
    use crate::{ATHROW, Code, GOTO, ICONST_0, IFEQ, POP, Pool};

    const STATIC: Method = Method { class: "a/C", is_static: true, name: "m", descriptor: "()V" };

    /// The `StackMapTable` of `code` of a static `()V` method, and the class index of `Throwable`.
    fn table(code: &mut Code, pool: &mut Pool) -> (Result<Option<Vec<u8>>, String>, [u8; 2]) {
        let table = stack_map(code, pool, &STATIC, &mut |_, _| None);
        (table, pool.class("java/lang/Throwable").to_be_bytes())
    }

    #[test]
    fn dead_code_is_one_block_from_its_end_to_the_next_label() {
        let (mut code, mut pool) = (Code::new(0), Pool::default());
        let l = code.new_label();
        code.ret("V");
        code.insn(ICONST_0);
        code.jump(IFEQ, l);
        code.ret("V");
        code.place(l);
        code.ret("V");
        let (table, [t0, t1]) = table(&mut code, &mut pool);
        assert_eq!(code.bytes, [0xb1, 0, 0, 0, 0, 0xbf, 0xbf]);
        assert_eq!(table, Ok(Some(vec![0, 2, 65, 7, t0, t1, 68, 7, t0, t1])));
        assert_eq!(code.max_stack, 1);
    }

    #[test]
    fn dead_code_needs_no_stack_and_its_jumps_no_frames() {
        let (mut code, mut pool) = (Code::new(0), Pool::default());
        let l = code.new_label();
        code.insn(ICONST_0);
        code.insn(ICONST_0);
        code.insn(POP);
        code.insn(POP);
        code.ret("V");
        for _ in 0..3 {
            code.insn(ICONST_0);
        }
        code.jump(IFEQ, l);
        code.place(l);
        code.ret("V");
        let (table, [t0, t1]) = table(&mut code, &mut pool);
        assert_eq!(code.bytes, [3, 3, 0x57, 0x57, 0xb1, 0, 0, 0, 0, 0, 0xbf, 0xbf]);
        assert_eq!(table, Ok(Some(vec![0, 2, 69, 7, t0, t1, 69, 7, t0, t1])));
        assert_eq!(code.max_stack, 2);
    }

    #[test]
    fn line_marks_start_dead_blocks() {
        let (mut code, mut pool) = (Code::new(0), Pool::default());
        code.line(1);
        code.ret("V");
        code.line(7);
        code.insn(ICONST_0);
        code.insn(POP);
        code.line(8);
        code.ret("V");
        let (table, [t0, t1]) = table(&mut code, &mut pool);
        assert_eq!(code.bytes, [0xb1, 0, 0xbf, 0xbf]);
        assert_eq!(table, Ok(Some(vec![0, 2, 65, 7, t0, t1, 65, 7, t0, t1])));
    }

    #[test]
    fn labels_without_jumps_start_dead_blocks() {
        let (mut code, mut pool) = (Code::new(0), Pool::default());
        code.ret("V");
        code.insn(ICONST_0);
        code.insn(POP);
        code.here();
        code.insn(ICONST_0);
        code.insn(POP);
        code.ret("V");
        let (table, [t0, t1]) = table(&mut code, &mut pool);
        assert_eq!(code.bytes, [0xb1, 0, 0xbf, 0, 0, 0xbf]);
        assert_eq!(table, Ok(Some(vec![0, 2, 65, 7, t0, t1, 65, 7, t0, t1])));
    }

    #[test]
    fn protected_ranges_split_dead_blocks_and_drop_them() {
        let (mut code, mut pool) = (Code::new(0), Pool::default());
        let start = code.here();
        code.aconst_null();
        code.insn(ATHROW);
        code.insn(ICONST_0);
        code.insn(POP);
        let end = code.here();
        code.ret("V");
        let handler = code.here();
        code.set_stack(1);
        code.insn(POP);
        code.ret("V");
        code.protect(start, end, handler, 0);
        let (table, [t0, t1]) = table(&mut code, &mut pool);
        assert_eq!(code.bytes, [0x01, 0xbf, 0, 0xbf, 0xbf, 0x57, 0xb1]);
        assert_eq!(table, Ok(Some(vec![0, 3, 66, 7, t0, t1, 65, 7, t0, t1, 64, 7, t0, t1])));
        assert_eq!(code.exceptions, [[0, 2, 5, 0]]);
    }

    #[test]
    fn stores_end_dead_blocks_in_methods_with_protected_ranges() {
        let (mut code, mut pool) = (Code::new(0), Pool::default());
        let start = code.here();
        code.aconst_null();
        code.insn(ATHROW);
        let end = code.here();
        code.aconst_null();
        code.store("L", 0);
        code.aconst_null();
        code.store("L", 0);
        code.ret("V");
        let handler = code.here();
        code.set_stack(1);
        code.insn(ATHROW);
        code.protect(start, end, handler, 0);
        let (table, _) = table(&mut code, &mut pool);
        assert!(table.is_ok(), "{table:?}");
        assert_eq!(code.bytes, [0x01, 0xbf, 0, 0xbf, 0, 0xbf, 0xbf, 0xbf]);
    }

    #[test]
    fn handlers_see_the_locals_of_their_range_and_the_caught_class() {
        let (mut code, mut pool) = (Code::new(0), Pool::default());
        let catch = pool.class("a/E");
        let (end, handler) = (code.new_label(), code.new_label());
        code.insn(ICONST_0);
        code.store("I", 0);
        let start = code.here();
        code.insn(ICONST_0);
        code.insn(POP);
        code.place(end);
        code.ret("V");
        code.place(handler);
        code.set_stack(1);
        code.insn(ATHROW);
        code.protect(start, end, handler, catch);
        let (table, _) = table(&mut code, &mut pool);
        let [e0, e1] = catch.to_be_bytes();
        assert_eq!(table, Ok(Some(vec![0, 1, 255, 0, 5, 0, 1, 1, 0, 1, 7, e0, e1])));
        assert_eq!(code.exceptions, [[2, 4, 5, catch]]);
    }

    #[test]
    fn handlers_do_not_see_the_locals_after_their_range() {
        let (mut code, mut pool) = (Code::new(0), Pool::default());
        let (end, handler) = (code.new_label(), code.new_label());
        code.insn(ICONST_0);
        code.store("I", 0);
        let start = code.here();
        code.aconst_null();
        code.store("Ljava/lang/Object;", 0);
        code.place(end);
        code.ret("V");
        code.place(handler);
        code.set_stack(1);
        code.insn(ATHROW);
        code.protect(start, end, handler, 0);
        let (table, [t0, t1]) = table(&mut code, &mut pool);
        assert_eq!(table, Ok(Some(vec![0, 1, 255, 0, 5, 0, 1, 1, 0, 1, 7, t0, t1])));
    }

    #[test]
    fn ill_formed_flow_is_refused() {
        let (mut code, mut pool) = (Code::new(1), Pool::default());
        let (other, join) = (code.new_label(), code.new_label());
        code.load("I", 0);
        code.jump(IFEQ, other);
        code.insn(ICONST_0);
        code.jump(GOTO, join);
        code.place(other);
        code.place(join);
        code.ret("V");
        let m = Method { descriptor: "(I)V", ..STATIC };
        let differ = stack_map(&mut code, &mut pool, &m, &mut |_, _| None).unwrap_err();
        assert!(differ.contains("stack heights differ"), "{differ}");
        assert_eq!(table(&mut Code::new(0), &mut pool).0, Err("no code".into()));
    }
}
