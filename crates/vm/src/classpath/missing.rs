//! The provider of NIR files that no directory, jar or library image holds.

use super::Classpath;

/// Supplies the NIR files of top-level names the classpath's roots do not define, e.g. by
/// lowering their TASTy; it does not touch the VM it serves.
pub trait MissingClasses {
    /// Returns the NIR file of top-level name `top` (`a.B$`), or `None` if there is none.
    fn nir(&mut self, top: &str) -> Option<Vec<u8>>;

    /// Takes the refusals recorded since the last call: why a top-level name asked for has no
    /// NIR file although its library defines it.
    fn take_refusals(&mut self) -> Vec<String>;

    /// Records again the refusal of the file of top-level name `top`, looked up again after
    /// `nir` found none.
    fn missed_again(&mut self, top: &str);

    /// Returns the refusal recorded for the file of the missing class `name`, if any.
    fn refusal(&self, name: &str) -> Option<String>;

    /// Lists the files whose NIR the provider defers to `supply`: their top-level classes stay
    /// missing until then (ADR 0149).
    fn deferred(&self) -> Vec<String>;

    /// Supplies the NIR files of deferred file `file`, by top-level name, or why it has none, and
    /// the names it refers to that nothing defines; the file is no longer deferred, and not
    /// deferred again.
    fn supply(
        &mut self,
        file: &str,
        lowered: Result<Vec<(String, Vec<u8>)>, String>,
        unresolved: Vec<String>,
    );

    /// Lists the files asked for that refer to top-level names nothing defines, by top-level name,
    /// each with those names (`p.Data`).
    fn unresolved(&self) -> &[(String, Vec<String>)];
}

impl Classpath {
    /// Asks `missing` for the NIR files of the top-level names the roots do not define.
    pub fn set_missing(&mut self, missing: Box<dyn MissingClasses>) {
        self.missing = Some(missing);
    }

    /// Tells the provider of missing names that `top`, which it did not supply, is looked up again.
    pub fn missed_again(&mut self, top: &str) {
        if let Some(missing) = self.missing.as_mut() {
            missing.missed_again(top);
        }
    }

    /// Takes the refusals the provider of missing names recorded since the last call.
    pub fn take_missing_refusals(&mut self) -> Vec<String> {
        self.missing.as_mut().map(|m| m.take_refusals()).unwrap_or_default()
    }

    /// The refusal the provider of missing names recorded for the file of class `name`.
    pub fn missing_refusal(&self, name: &str) -> Option<String> {
        self.missing.as_ref()?.refusal(name)
    }

    /// The files the provider of missing names defers.
    pub fn deferred_missing(&self) -> Vec<String> {
        self.missing.as_ref().map(|m| m.deferred()).unwrap_or_default()
    }

    /// Supplies the provider of missing names with the NIR files of its deferred file `file`, or
    /// why it has none, and the names `unresolved` it refers to that nothing defines.
    pub fn supply_missing(
        &mut self,
        file: &str,
        lowered: Result<Vec<(String, Vec<u8>)>, String>,
        unresolved: Vec<String>,
    ) {
        if let Some(missing) = self.missing.as_mut() {
            missing.supply(file, lowered, unresolved);
        }
    }

    /// Lists the files the provider of missing names was asked for that refer to names nothing
    /// defines, each with those names.
    pub fn unresolved_missing(&self) -> &[(String, Vec<String>)] {
        self.missing.as_ref().map(|m| m.unresolved()).unwrap_or_default()
    }
}
