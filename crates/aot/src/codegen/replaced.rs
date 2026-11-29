//! Library methods the VM replaces natively by a body the codegen writes: the stack trace
//! element of a frame, the `ServiceLoader` of a service's providers.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::InstBuilder;
use nir::{GlobalId, Pool};

pub enum Replaced {
    /// `StackTrace.withNameFromUnwind`, whose instruction pointer is parameter `ip`.
    Element { ip: usize },
    /// `ServiceLoader.load`, whose service class is parameter `service`.
    Services { service: usize },
}

/// The body the codegen writes for library method `g`.
pub fn replaced(pool: &Pool, g: GlobalId) -> Option<Replaced> {
    let (owner, sig) = (pool.top_name(g), pool.member_sig(g)?);
    if let Some(ip) = vm::element_ip_index(owner, sig) {
        return Some(Replaced::Element { ip });
    }
    match owner {
        "java.util.ServiceLoader$" if vm::is_load(sig, 'O') => Some(Replaced::Services { service: 1 }),
        "java.util.ServiceLoader" if vm::is_load(sig, 'o') => Some(Replaced::Services { service: 0 }),
        _ => None,
    }
}

impl FnBuilder<'_, '_> {
    pub fn replaced_body(&mut self, replaced: Replaced) -> R<()> {
        let block = self.b.create_block();
        self.b.append_block_params_for_function_params(block);
        self.b.switch_to_block(block);
        let params = self.b.block_params(block).to_vec();
        let result = match replaced {
            Replaced::Element { ip } => self.trace_element(params[ip])?,
            Replaced::Services { service } => self.service_loader(params[service])?,
        };
        self.b.ins().return_(&[result]);
        Ok(())
    }
}
