use crate::Lower;
use tasty::Place;
use typer::tpd::TNodeId;

impl Lower<'_> {
    /// Charges the time from here on to `phase`, and to the class `td` defines and its source
    /// file if it defines one, no file for a class inlined from a library; gives the lowering
    /// back for the phase's call.
    pub fn at(&mut self, phase: &'static str, td: TNodeId) -> &mut Self {
        if self.u.profiles() {
            let class = self.tpd.sym(td).filter(|&s| self.u.is_class(s));
            let span = self.tpd.span(td).without_inlined_call();
            let in_file = class.is_some() && span.exists() && !span.is_in_other_source();
            let file = in_file.then(|| self.sources.index(span.start()) as u32);
            self.u.profile_at(Place { phase, file, class });
        }
        self
    }
}
