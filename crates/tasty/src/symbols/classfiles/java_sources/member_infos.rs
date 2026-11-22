//! The fields and methods of a Java source's class as javac writes them: signatures,
//! descriptors and annotations.

use super::Located;
use super::class_info::Signatures;
use super::resolve::{Resolved, resolve};
use super::syntax::{Annotation as SyntaxAnnotation, Field, Method};
use crate::symbols::Universe;
use classfile::{ACC_STATIC, Annotation, MemberInfo};
use names::nme;

impl Signatures<'_> {
    /// The signature, descriptor and annotations of field `f`.
    pub fn field(&mut self, u: &mut Universe, f: &Field) -> Result<MemberInfo, String> {
        let (sig, descriptor) = self.ty(u, &f.ty)?;
        Ok(MemberInfo {
            access: f.access,
            name: f.name.clone(),
            descriptor,
            signature: Some(sig),
            constant: f.constant.clone(),
            annotation_default: false,
            param_names: Vec::new(),
            annotations: self.member_annotations(u, &f.annotations),
        })
    }

    /// The signature and descriptor of method `m` of class `at`; an inner class's constructor's
    /// descriptor takes the outer instance first, as javac writes it.
    pub fn method(&mut self, u: &mut Universe, at: &Located, m: &Method) -> Result<MemberInfo, String> {
        let outer_vars = (self.scope.vars.len(), self.erased_vars.len());
        let mut signature = self.type_params(u, &m.type_params)?;
        let mut descriptor = String::from("(");
        if m.name == nme::CONSTRUCTOR
            && at.class().access & ACC_STATIC == 0
            && let Some(outer) = at.outer()
        {
            descriptor.push_str(&format!("L{};", outer.internal));
        }
        signature.push('(');
        for (_, p) in &m.params {
            let (sig, desc) = self.ty(u, p)?;
            signature.push_str(&sig);
            descriptor.push_str(&desc);
        }
        let (sig, desc) = self.ty(u, &m.result)?;
        signature.push_str(&format!("){sig}"));
        descriptor.push_str(&format!("){desc}"));
        self.scope.vars.truncate(outer_vars.0);
        self.erased_vars.truncate(outer_vars.1);
        let (access, name, annotation_default) = (m.access, m.name.clone(), m.annotation_default);
        Ok(MemberInfo {
            access,
            name,
            descriptor,
            signature: Some(signature),
            constant: None,
            annotation_default,
            param_names: m.params.iter().map(|(n, _)| Some(n.clone())).collect(),
            annotations: self.member_annotations(u, &m.annotations),
        })
    }

    /// The annotations `annots` of a member that dotty's parser keeps, those whose class is not
    /// found left out.
    fn member_annotations(
        &mut self,
        u: &mut Universe,
        annots: &Option<Vec<SyntaxAnnotation>>,
    ) -> Vec<Annotation> {
        let kept = annots.iter().flatten().filter(|a| a.args.is_some());
        kept.filter_map(|a| self.annotation(u, a).ok()).collect()
    }

    /// The class-file form of annotation `a`; the refusal of a name not found.
    pub fn annotation(&mut self, u: &mut Universe, a: &SyntaxAnnotation) -> Result<Annotation, String> {
        let names: Vec<&str> = a.name.iter().map(String::as_str).collect();
        let Resolved::Class(c) = resolve(u, self.sources, &self.scope, &names)? else {
            return Err(format!("annotation `@{}` of a type variable", names.join(".")));
        };
        let mut class_elements = Vec::new();
        for (element, class) in &a.class_elements {
            let names: Vec<&str> = class.iter().map(String::as_str).collect();
            if let Ok(Resolved::Class(c)) = resolve(u, self.sources, &self.scope, &names) {
                class_elements.push((element.clone(), format!("L{c};")));
            }
        }
        let enum_elements = a.enum_elements.clone();
        Ok(Annotation { descriptor: format!("L{c};"), enum_elements, class_elements })
    }
}
