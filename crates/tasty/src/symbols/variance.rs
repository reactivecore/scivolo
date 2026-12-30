//! The variances of type parameters: a class's, and those of the type lambda an alias, opaque
//! or abstract type defines.

use super::{Flags, Kind, SymbolId, Universe};
use crate::tags::{
    CONTRAVARIANT, COVARIANT, LAMBDAtpt, STABLE, TYPEBOUNDS, TYPEBOUNDStpt, TYPELAMBDAtype, TYPEPARAM,
};
use crate::{Ast, Binder, NodeId, Type, TypeId};

/// How deep below its definition a type's lambda is looked for.
const LAMBDA_DEPTH: u32 = 3;

impl Universe {
    /// The variances of the type parameters of class or type `s`, +1, -1 or 0 each, those of
    /// the parameters it declares for a type without a tree; none for a type that takes no
    /// parameters.
    pub fn variances(&self, s: SymbolId) -> Vec<i8> {
        let kind = self.symbol(s).kind;
        let script_type = matches!(kind, Kind::Type | Kind::TypeParam) && self.symbol(s).tree.is_none();
        if script_type && let Some(v) = self.info_lambda_variances(s) {
            return v;
        }
        if kind == Kind::Class || script_type {
            return self.type_params(s).into_iter().map(|p| variance(self.symbol(p).flags)).collect();
        }
        let Some((file, id)) = self.symbol(s).tree else { return Vec::new() };
        let (ast, _) = self.file(file);
        let Some(lambda) = find_lambda(ast, id, LAMBDA_DEPTH) else { return Vec::new() };
        let params = ast.kids(lambda).iter().filter(|&&k| ast.tag(k) == TYPEPARAM);
        params
            .map(|&p| variance(ast.kids(p).iter().fold(Flags::default(), |f, &m| f.with(ast.tag(m)))))
            .collect()
    }

    /// The variances the type lambda of the recorded bounds or alias of `s` declares.
    fn info_lambda_variances(&self, s: SymbolId) -> Option<Vec<i8>> {
        let mut t = *self.infos.get(&s)?;
        if let Type::Bounds(_, hi) = *self.types.get(t) {
            t = hi;
        }
        let Type::Lambda { binder, .. } = *self.types.get(t) else { return None };
        self.declared_variances(binder)
    }

    /// The variances of the type parameters of type constructor `t`: an abstract or opaque
    /// type's own or those a refinement declares, an alias's where one of its parameters carries
    /// `+` or `-`, those of the occurrences in an alias's type lambda without them, in the upper
    /// bound of that lambda approximated through a prefix that is not a path (dotty's
    /// `paramVarianceSign`, bivariant as +1), else those of its class (dotty's
    /// `boundsFromParams`).
    pub fn constructor_variances(&mut self, t: TypeId) -> Vec<i8> {
        if let Some(s) = self.referenced(t)
            && matches!(self.symbol(s).kind, Kind::Type | Kind::TypeParam)
        {
            let own = self.variances(s);
            let Some(alias) = self.alias_of(s) else { return self.with_refined_variances(t, own) };
            if own.iter().any(|&v| v != 0) {
                return own;
            }
            let alias = self.approximated_alias_upper(t, s).unwrap_or(alias);
            if let Some(found) = self.lambda_variance_flags(alias, &[]) {
                return found.into_iter().map(super::higher_kinds::sign).collect();
            }
        }
        let refined = self.with_refined_variances(t, Vec::new());
        if !refined.is_empty() {
            return refined;
        }
        self.class_symbol(t).map(|c| self.variances(c)).unwrap_or_default()
    }

    /// Records the variances of type parameters `params` as those type lambda `binder`, made
    /// outside TASTy, declares.
    pub fn declare_variances(&mut self, binder: Binder, params: &[SymbolId]) {
        let variances = params.iter().map(|&p| variance(self.symbol(p).flags)).collect();
        self.outside.lambda_variances.insert(binder, variances);
    }

    /// Records `variances` as those type lambda `binder`, made outside TASTy, declares.
    pub fn declare_lambda_variances(&mut self, binder: Binder, variances: Vec<i8>) {
        self.outside.lambda_variances.insert(binder, variances);
    }

    /// Records type lambda `binder`, made outside TASTy, as one whose variances are structural
    /// (dotty's `HKTypeLambda` without declared variances, such as `[X] =>> F[X]`).
    pub fn declare_structural_lambda(&mut self, binder: Binder) {
        self.outside.structural_lambdas.insert(binder);
    }

    /// Whether type lambda `binder` was recorded by `declare_structural_lambda`, or is a
    /// `TYPELAMBDAtype` that is the alias or upper bound of bounds without variances after it.
    pub fn is_structural_lambda(&self, binder: Binder) -> bool {
        if self.outside.structural_lambdas.contains(&binder) {
            return true;
        }
        let Some((ast, id)) = self.file_lambda(binder) else { return false };
        bounds_variances(ast, id).is_some_and(|v| v.is_empty())
    }

    /// The tree of `TYPELAMBDAtype` `binder` in its TASTy file, if it is one.
    fn file_lambda(&self, binder: Binder) -> Option<(&Ast, NodeId)> {
        if !self.is_file_binder(binder) {
            return None;
        }
        let (ast, _) = self.file(binder.0);
        let id = ast.at(binder.1)?;
        (ast.tag(id) == TYPELAMBDAtype).then_some((ast, id))
    }

    /// Whether type parameter `s` is declared covariant or contravariant.
    pub fn has_variance(&self, s: SymbolId) -> bool {
        variance(self.symbol(s).flags) != 0
    }

    /// The variances type lambda `binder` declares: those recorded, those of a `TYPELAMBDAtype`'s
    /// modifiers or after the bounds it is the alias or upper bound of (dotty's `readVariances`),
    /// or those of the parameters of a `LAMBDAtpt` over bounds (dotty's
    /// `isDeclaredVarianceLambda`); `None` where they are structural.
    pub fn declared_variances(&self, binder: Binder) -> Option<Vec<i8>> {
        if let Some(v) = self.outside.lambda_variances.get(&binder) {
            return Some(v.clone());
        }
        let Binder(file, addr) = binder;
        if !self.is_file_binder(binder) {
            return None;
        }
        let (ast, _) = self.file(file);
        let id = ast.at(addr)?;
        let kids = ast.kids(id);
        let declared: Vec<i8> = match ast.tag(id) {
            TYPELAMBDAtype => match variances_among(ast, kids) {
                own if own.is_empty() => bounds_variances(ast, id).unwrap_or_default(),
                own => own,
            },
            LAMBDAtpt if kids.last().is_some_and(|&b| ast.tag(ast.deref(b)) == TYPEBOUNDStpt) => {
                let params = kids.iter().filter(|&&k| ast.tag(k) == TYPEPARAM);
                let flags = |p: NodeId| ast.kids(p).iter().fold(Flags::default(), |f, &m| f.with(ast.tag(m)));
                params.map(|&p| variance(flags(p))).collect()
            }
            _ => return None,
        };
        (!declared.is_empty()).then_some(declared)
    }

    /// Whether `binder` is that of a type in a TASTy file.
    pub fn is_file_binder(&self, binder: Binder) -> bool {
        binder.0.0 < self.files.len() as u32
    }
}

fn is_variance(tag: u8) -> bool {
    matches!(tag, STABLE | COVARIANT | CONTRAVARIANT)
}

/// The variances among trees `kids`, in order.
fn variances_among(ast: &Ast, kids: &[NodeId]) -> Vec<i8> {
    kids.iter().map(|&k| ast.tag(k)).filter(|&t| is_variance(t)).map(tag_variance).collect()
}

/// The variances after the `TYPEBOUNDS` whose alias or upper bound is tree `id`; `None` if `id`
/// is not one.
fn bounds_variances(ast: &Ast, id: NodeId) -> Option<Vec<i8>> {
    let parent = (0..id.0).rev().map(NodeId).find(|&p| ast.kids(p).contains(&id))?;
    let kids = ast.kids(parent);
    let last_type = kids.iter().rev().find(|&&k| !is_variance(ast.tag(k)));
    (ast.tag(parent) == TYPEBOUNDS && last_type == Some(&id)).then(|| variances_among(ast, kids))
}

fn tag_variance(tag: u8) -> i8 {
    match tag {
        COVARIANT => 1,
        CONTRAVARIANT => -1,
        _ => 0,
    }
}

fn variance(flags: Flags) -> i8 {
    match (flags.has(COVARIANT), flags.has(CONTRAVARIANT)) {
        (true, _) => 1,
        (_, true) => -1,
        _ => 0,
    }
}

/// The first type lambda among the trees below `id`, at most `depth` levels down.
fn find_lambda(ast: &Ast, id: NodeId, depth: u32) -> Option<NodeId> {
    let depth = depth.checked_sub(1)?;
    ast.kids(id).iter().map(|&k| ast.deref(k)).find_map(|k| match ast.tag(k) {
        LAMBDAtpt => Some(k),
        _ => find_lambda(ast, k, depth),
    })
}
