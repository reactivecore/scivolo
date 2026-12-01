//! Operations the lowering leaves in NIR form, executed from the NIR instruction.

use super::Flow;
use crate::layout;
use crate::{Vm, VmError};
use nir::{Op, Type, TypeId, Val};

pub mod arith;
pub(super) mod boxing;
pub mod int;
mod zones;

pub use boxing::helper as box_method;

impl Vm {
    pub fn op(&mut self, op: &Op, slots: &[u64]) -> Flow {
        match op {
            Op::Load { ty, ptr, .. } => {
                let addr = self.val(*ptr, slots)?;
                Ok(self.load_ty(addr as usize, *ty))
            }
            Op::Store { ty, ptr, value, .. } => {
                let (addr, v) = (self.val(*ptr, slots)?, self.val(*value, slots)?);
                self.store_ty(addr as usize, *ty, v);
                Ok(0)
            }
            Op::Elem { ty, ptr, indexes } => {
                let base = self.val(*ptr, slots)?;
                self.elem_addr(*ty, base, indexes, slots)
            }
            Op::Stackalloc { ty, n } => {
                let n = self.index(*n, slots)?.max(1) as usize;
                self.frame_alloc(n * layout::size_of(&self.world.pool, *ty) as usize)
            }
            Op::Fence(_) => Ok(0),
            Op::Classalloc { name, zone } => {
                let cls = self.link(*name)?;
                match zone {
                    Some(zone) => {
                        let zone = self.val(*zone, slots)?;
                        self.zone_object(cls, zone)
                    }
                    None => Ok(self.alloc_object(cls) as u64),
                }
            }
            Op::Field { obj, name } => {
                let obj = self.val(*obj, slots)? as usize;
                if obj == 0 {
                    return self.null_pointer();
                }
                Ok((obj + self.field_offset(*name)?) as u64)
            }
            Op::As { ty, obj } => {
                let v = self.val(*obj, slots)?;
                if v != 0 && self.class_of_type(*ty)?.is_some() && !self.is_instance(v as usize, *ty)? {
                    let from = self.class(self.class_of(v as usize)).rtti as u64;
                    let to = self.class_of_type(*ty)?.map_or(0, |c| self.class(c).rtti as u64);
                    self.throw_runtime("D14throwClassCastR_R_nEO", &[from, to])?;
                }
                Ok(v)
            }
            Op::SizeOf(ty) => match self.world.pool.ty(*ty).clone() {
                Type::Ref { name, .. } if name != self.world.top("scala.runtime.BoxedUnit") => {
                    let cls = self.link(name)?;
                    Ok(self.class(cls).size as u64)
                }
                _ => Ok(layout::size_of(&self.world.pool, *ty) as u64),
            },
            Op::AlignmentOf(ty) => Ok(layout::align_of(&self.world.pool, *ty) as u64),
            Op::Var(_) => self.frame_alloc(8),
            Op::Varload(slot) => {
                let addr = self.val(*slot, slots)?;
                Ok(crate::heap::read(addr as usize))
            }
            Op::Varstore { slot, value } => {
                let (addr, v) = (self.val(*slot, slots)?, self.val(*value, slots)?);
                crate::heap::write(addr as usize, v);
                Ok(0)
            }
            Op::Arrayalloc { ty, init, zone } => self.array_alloc(*ty, *init, *zone, slots),
            Op::Extract { aggr, indexes } => {
                let (offset, ty) = self.aggregate_member(*aggr, indexes)?;
                let base = self.val(*aggr, slots)? as usize;
                Ok(match (base, self.is_aggregate(ty)) {
                    (0, _) => 0,
                    (_, true) => (base + offset) as u64,
                    (_, false) => self.load_ty(base + offset, ty),
                })
            }
            Op::Insert { aggr, value, indexes } => {
                let (offset, ty) = self.aggregate_member(*aggr, indexes)?;
                let aggr_ty = self.val_ty(*aggr);
                let aggr_ty = TypeId(self.world.pool.types.intern(aggr_ty));
                let size = layout::size_of(&self.world.pool, aggr_ty) as usize;
                let (base, v) = (self.val(*aggr, slots)? as usize, self.val(*value, slots)?);
                let copy = self.blob(size)?;
                if base != 0 {
                    crate::heap::copy(base, copy, size);
                }
                match self.is_aggregate(ty) {
                    true if v != 0 => crate::heap::copy(
                        v as usize,
                        copy + offset,
                        layout::size_of(&self.world.pool, ty) as usize,
                    ),
                    true => {}
                    false => self.store_ty(copy + offset, ty, v),
                }
                Ok(copy as u64)
            }
            Op::Dynmethod { obj, sig } => {
                let obj = self.val(*obj, slots)? as usize;
                self.dyn_method(obj, *sig)
            }
            _ => Err(VmError::Unsupported("op the lowering handles".into()).into()),
        }
    }

    /// Whether values of `ty` are aggregates, represented by the address of their bytes.
    /// The byte offset and type of the member `indexes` selects in aggregate value `aggr`.
    fn aggregate_member(&mut self, aggr: nir::ValId, indexes: &[i32]) -> Flow<(usize, TypeId)> {
        let aggr_ty = self.val_ty(aggr);
        let mut ty = TypeId(self.world.pool.types.intern(aggr_ty));
        let mut offset = 0;
        for &i in indexes {
            match self.world.pool.ty(ty).clone() {
                Type::StructValue(tys) => {
                    offset += layout::struct_layout(&self.world.pool, &tys).1[i as usize] as usize;
                    ty = tys[i as usize];
                }
                Type::ArrayValue(elem, _) => {
                    offset += i as usize * layout::size_of(&self.world.pool, elem) as usize;
                    ty = elem;
                }
                other => return Err(VmError::Unsupported(format!("extract from {other:?}")).into()),
            }
        }
        Ok((offset, ty))
    }

    fn array_alloc(
        &mut self,
        elem: nir::TypeId,
        init: nir::ValId,
        zone: Option<nir::ValId>,
        slots: &[u64],
    ) -> Flow {
        let cls = self.array_class(elem)?;
        match self.world.pool.val(init).clone() {
            Val::ArrayValue(_, items) => {
                let arr = self.alloc_array(cls, items.len());
                for (i, item) in items.iter().enumerate() {
                    let v = self.val(*item, slots)?;
                    let addr = self.array_elem(arr as u64, i as u64, elem)?;
                    self.store_ty(addr, elem, v);
                }
                Ok(arr as u64)
            }
            _ => {
                let len = self.index(init, slots)?;
                if len < 0 {
                    return self.throw_new("java.lang.NegativeArraySizeException");
                }
                if let Some(zone) = zone {
                    let zone = self.val(zone, slots)?;
                    return self.zone_array(cls, len as usize, zone);
                }
                Ok(self.alloc_array(cls, len as usize) as u64)
            }
        }
    }
}
