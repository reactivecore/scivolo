//! The object's symbols: functions, class metadata, module load functions and runtime imports,
//! declared on first use.

use super::RttiLayout;
use super::c_names;
use super::linktime::Linktime;
use crate::R;
use crate::classes::ClassId;
use crate::exports;
use crate::optimize::Facts;
use crate::reach::Reach;
use cranelift_codegen::ir::{AbiParam, Signature, types};
use cranelift_codegen::isa::CallConv;
use cranelift_module::{DataId, FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use nir::{Attr, DefnKind, GlobalId};
use rustc_hash::{FxHashMap, FxHashSet};

/// The C names of exported functions the C runtime defines itself; these keep their mangled names.
const C_DEFINED: [&str; 1] = [super::modules::AWAIT];

pub struct Decls {
    pub call_conv: CallConv,
    pub ptr: types::Type,
    pub rtti: RttiLayout,
    pub module_slots: DataId,
    /// Whether functions check the stack and appear in stack traces (not with `--entry`).
    pub stack_checks: bool,
    /// Whether functions poll for the collector, bracket blocking calls and guard the calls from
    /// C (multithreading).
    pub polls: bool,
    /// Whether threads share the program's memory (multithreading): modules are constructed
    /// through `module_load.c`, `@volatile` fields and ordered loads and stores are atomic and
    /// the final fields published safely are fenced.
    pub concurrent: bool,
    /// Whether the C runtime has one-shot continuations (multithreading), whose C functions may
    /// return on another stack and thread.
    pub continuations: bool,
    /// Functions written without NIR so far.
    pub generated: FxHashSet<String>,
    pub frames: super::frames::Frames,
    pub all_classes: DataId,
    funcs: FxHashMap<GlobalId, FuncId>,
    rttis: FxHashMap<ClassId, DataId>,
    /// The load function of each module used.
    pub loads: FxHashMap<ClassId, FuncId>,
    imports: FxHashMap<&'static str, FuncId>,
    pub strings: FxHashMap<Vec<u16>, DataId>,
    /// Constants defined so far, which number their names.
    pub anon: usize,
    /// The C source of each variadic call shim.
    pub shims: Vec<String>,
    pub globals: FxHashMap<GlobalId, DataId>,
    /// Global variables and their sizes, which the collector scans.
    pub roots: Vec<(DataId, usize)>,
    pub linktime: Linktime,
    pub facts: Facts,
    /// The instances of the constant modules used.
    pub constant_modules: FxHashMap<ClassId, DataId>,
    /// The bit table of each trait tested for, defined with the tables (`tables::trait_bits`).
    pub trait_bits: FxHashMap<ClassId, DataId>,
    /// The thunk of each C function called through a guarded call (`c_unwind`).
    pub thunks: FxHashMap<FuncId, FuncId>,
}

impl Decls {
    /// Declares the module slots and the array of all classes of an executable whose metadata has
    /// layout `rtti` and whose link-time properties are those of `linktime`.
    pub fn new(module: &mut ObjectModule, rtti: RttiLayout, linktime: Linktime) -> R<Self> {
        let mut declare = |name: &str, linkage, writable| {
            module.declare_data(name, linkage, writable, false).map_err(|e| e.to_string())
        };
        let module_slots = declare("scivolo_aot_modules", Linkage::Export, true)?;
        let all_classes = declare("scivolo_aot_classes", Linkage::Export, false)?;
        Ok(Decls {
            stack_checks: true,
            polls: false,
            concurrent: false,
            continuations: false,
            generated: FxHashSet::default(),
            frames: Default::default(),
            all_classes,
            call_conv: module.isa().default_call_conv(),
            ptr: module.target_config().pointer_type(),
            rtti,
            module_slots,
            funcs: FxHashMap::default(),
            rttis: FxHashMap::default(),
            loads: FxHashMap::default(),
            imports: FxHashMap::default(),
            strings: FxHashMap::default(),
            anon: 0,
            shims: Vec::new(),
            globals: FxHashMap::default(),
            roots: Vec::new(),
            linktime,
            facts: Facts::default(),
            constant_modules: FxHashMap::default(),
            trait_bits: FxHashMap::default(),
            thunks: FxHashMap::default(),
        })
    }

    /// Function `g`, reached for compilation, or the C function of extern `g`, or the stub of an
    /// unsupported continuation function. An exported function is defined under its C name;
    /// C names that clash are refused (`c_names`).
    pub fn func(&mut self, module: &mut ObjectModule, reach: &mut Reach, g: GlobalId) -> R<FuncId> {
        if let Some(&id) = self.funcs.get(&g) {
            return Ok(id);
        }
        reach.record_libraries(g);
        let defn = reach.world.defn(g).map_err(|e| e.to_string())?;
        let c_name = match &defn.kind {
            DefnKind::Declare { .. } => c_names::extern_name(&reach.world.pool, g),
            _ => None,
        };
        if let (DefnKind::Declare { ty } | DefnKind::Define { ty, .. }, Some(name)) = (&defn.kind, c_name) {
            self.check_c_struct_values(&reach.world.pool, *ty)
                .map_err(|e| format!("{e} (C function {name})"))?;
            let sig = self.signature(&reach.world.pool, *ty)?;
            let id = match super::stubs::is_unsupported_continuation(&name, self.continuations) {
                true => self.unsupported(module, &name, sig, "continuations")?,
                false => {
                    c_names::check_binding(module, reach, &self.funcs, g, &name, &sig)?;
                    module.declare_function(&name, Linkage::Import, &sig).map_err(|e| e.to_string())?
                }
            };
            self.funcs.insert(g, id);
            return Ok(id);
        }
        reach.func(g)?;
        let defn = reach.world.defn(g).map_err(|e| e.to_string())?;
        let DefnKind::Define { ty, .. } = defn.kind else { unreachable!("reached a non-function") };
        let sig = self.signature(&reach.world.pool, ty)?;
        let exported = exports::c_name(&reach.world.pool, &defn).filter(|n| !C_DEFINED.contains(&n.as_str()));
        if exported.is_some() || defn.attrs.iter().any(Attr::is_extern) {
            let of = exports::scala_name(&reach.world.pool, &defn);
            self.check_c_struct_values(&reach.world.pool, ty).map_err(|e| format!("{e} ({of})"))?;
        }
        let (name, linkage) = match exported {
            Some(name) => {
                c_names::check_export(module, reach, &self.funcs, g, &name, &sig)?;
                (name, Linkage::Export)
            }
            None => (format!("_S{}", reach.world.pool.mangle(g)), Linkage::Local),
        };
        let id = module.declare_function(&name, linkage, &sig).map_err(|e| e.to_string())?;
        self.funcs.insert(g, id);
        Ok(id)
    }

    /// The metadata of `cls`, the object `classOf[C]`, defined with the tables; writable if objects
    /// have a lock word.
    pub fn rtti(&mut self, module: &mut ObjectModule, reach: &Reach, cls: ClassId) -> R<DataId> {
        if let Some(&id) = self.rttis.get(&cls) {
            return Ok(id);
        }
        let name = format!("_S{}", reach.world.pool.mangle(reach.classes.get(cls).name));
        let writable = reach.classes.header.has_lock_word();
        let id = module.declare_data(&name, Linkage::Local, writable, false).map_err(|e| e.to_string())?;
        self.rttis.insert(cls, id);
        Ok(id)
    }

    /// The load function of module `cls`, which returns its instance; defined with the tables.
    pub fn module_load(&mut self, module: &mut ObjectModule, reach: &mut Reach, cls: ClassId) -> R<FuncId> {
        if let Some(&id) = self.loads.get(&cls) {
            return Ok(id);
        }
        reach.module(cls)?;
        if let Some(ctor) = reach.constructor(cls) {
            self.func(module, reach, ctor)?;
        }
        let mut sig = Signature::new(self.call_conv);
        sig.returns.push(AbiParam::new(self.ptr));
        let name = format!("_S{}.load", reach.world.pool.mangle(reach.classes.get(cls).name));
        let id = module.declare_function(&name, Linkage::Local, &sig).map_err(|e| e.to_string())?;
        self.loads.insert(cls, id);
        Ok(id)
    }

    /// The C function `name`, taking `params` and returning `ret`.
    pub fn import(
        &mut self,
        module: &mut ObjectModule,
        name: &'static str,
        params: &[types::Type],
        ret: Option<types::Type>,
    ) -> R<FuncId> {
        if let Some(&id) = self.imports.get(name) {
            return Ok(id);
        }
        let mut sig = Signature::new(self.call_conv);
        sig.params.extend(params.iter().map(|&t| AbiParam::new(t)));
        sig.returns.extend(ret.map(AbiParam::new));
        let id = module.declare_function(name, Linkage::Import, &sig).map_err(|e| e.to_string())?;
        self.imports.insert(name, id);
        Ok(id)
    }
}
