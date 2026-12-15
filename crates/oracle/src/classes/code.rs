//! A method's `Code` attribute (JVMS §4.7.3) as a part: its instructions, limits, exception
//! table and attributes.

use classfile::{Bytes, read_attributes};

use super::attributes::attribute;
use super::constants::Constants;
use super::opcodes::{ARRAY_TYPES, OPCODES, Operands};
use crate::tree::Part;

/// Decodes `Code` attribute `body`: its instructions as entries `pc: mnemonic operands`, and the
/// parts `max`, `Exception table` and its attributes.
pub fn code(body: &[u8], c: &Constants) -> Result<Part, String> {
    let mut b = Bytes::new(body, 0);
    let max = Part::with("max", vec![format!("stack {}", b.u2()?), format!("locals {}", b.u2()?)]);
    let len = b.u4()? as usize;
    let bytes = b.take(len)?;
    let mut insns = Vec::new();
    let mut pc = 0;
    while pc < bytes.len() {
        let (text, next) = instruction(bytes, pc, c)?;
        insns.push(format!("{pc}: {text}"));
        pc = next;
    }

    let handlers = (0..b.u2()?).map(|_| {
        let (from, to, target) = (b.u2()?, b.u2()?, b.u2()?);
        Ok(format!("{from} {to} {target} {}", c.class(b.u2()?)?))
    });
    let handlers = Part::with("Exception table", handlers.collect::<Result<_, String>>()?);
    let mut parts = vec![max, handlers];
    for a in read_attributes(&mut b, c.pool)? {
        parts.push(attribute(&a.name, &a.body, c)?);
    }
    if !b.done() {
        return Err("bytes after the Code attribute".into());
    }
    Ok(Part { label: "Code".into(), entries: insns, parts })
}

/// Decodes the instruction at `pc` of `code`: its text and the offset of the next one.
fn instruction(code: &[u8], pc: usize, c: &Constants) -> Result<(String, usize), String> {
    let mut b = Bytes::new(code, pc);
    let op = b.u1()?;
    let &(name, operands) = OPCODES.get(usize::from(op)).ok_or_else(|| format!("opcode {op:#x} at {pc}"))?;
    let jump = |offset: i64| (pc as i64 + offset).to_string();
    let operand = match operands {
        Operands::None => String::new(),
        Operands::Byte => (b.u1()? as i8).to_string(),
        Operands::Short => (b.u2()? as i16).to_string(),
        Operands::Local => b.u1()?.to_string(),
        Operands::Iinc => format!("{}, {}", b.u1()?, b.u1()? as i8),
        Operands::Pool1 => c.text(u16::from(b.u1()?))?,
        Operands::Pool2 => c.text(b.u2()?)?,
        Operands::Interface => format!("{}, {}", c.text(b.u2()?)?, b.u2()?),
        Operands::Dynamic => format!("{}, {}", c.text(b.u2()?)?, b.u2()?),
        Operands::ArrayType => {
            let t = b.u1()?;
            ARRAY_TYPES
                .get(usize::from(t).wrapping_sub(4))
                .map_or_else(|| format!("type {t}"), |s| (*s).into())
        }
        Operands::Dimensions => format!("{}, {}", c.text(b.u2()?)?, b.u1()?),
        Operands::Jump => jump(i64::from(b.u2()? as i16)),
        Operands::JumpWide => jump(i64::from(b.u4()? as i32)),
        Operands::TableSwitch | Operands::LookupSwitch => {
            switch(&mut b, pc, operands == Operands::TableSwitch)?
        }
        Operands::Wide => wide(&mut b)?,
    };
    let text = if operand.is_empty() { name.to_owned() } else { format!("{name} {operand}") };
    Ok((text, b.at()))
}

/// Decodes the operands of a `tableswitch` or `lookupswitch` at `pc`: its padding, cases and
/// targets.
fn switch(b: &mut Bytes, pc: usize, table: bool) -> Result<String, String> {
    let padding = b.take((4 - (pc + 1) % 4) % 4)?;
    let pad = if padding.iter().any(|&p| p != 0) { format!(" padding {padding:x?}") } else { String::new() };
    let target = |offset: u32| pc as i64 + i64::from(offset as i32);
    let default = target(b.u4()?);
    let mut cases = Vec::new();
    if table {
        let (low, high) = (b.u4()? as i32, b.u4()? as i32);
        for key in i64::from(low)..=i64::from(high) {
            cases.push(format!("{key}: {}", target(b.u4()?)));
        }
    } else {
        for _ in 0..b.u4()? {
            let key = b.u4()? as i32;
            cases.push(format!("{key}: {}", target(b.u4()?)));
        }
    }
    Ok(format!("{{ {}, default: {default} }}{pad}", cases.join(", ")))
}

/// Decodes the instruction `wide` modifies: its mnemonic with its two-byte local index, and the
/// increment of `iinc`.
fn wide(b: &mut Bytes) -> Result<String, String> {
    let op = b.u1()?;
    let &(name, operands) = OPCODES.get(usize::from(op)).ok_or_else(|| format!("wide opcode {op:#x}"))?;
    match operands {
        Operands::Local => Ok(format!("{name} {}", b.u2()?)),
        Operands::Iinc => Ok(format!("{name} {}, {}", b.u2()?, b.u2()? as i16)),
        _ => Err(format!("wide {name}")),
    }
}
