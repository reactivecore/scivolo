// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala

use super::super::Refusal;

/// How many candidates the searches nested in one outermost candidate may try (dotty's
/// `-Ximplicit-search-limit`); as each nesting level tries one, it also bounds how deep they nest.
const MAX_TRIES: u32 = 50_000;

/// The refusal of a search past `MAX_TRIES`.
const TOO_LARGE: Refusal = Refusal::gap("implicit search too costly");

/// How many candidates the searches nested in the outermost candidate tried (dotty's
/// `nestedSearches`).
#[derive(Default)]
pub struct Tries(u32);

impl Tries {
    /// Counts a candidate about to be tried, restarting at an `outermost` one; refused past
    /// `MAX_TRIES` (dotty's `searchTooLarge`).
    pub fn count(&mut self, outermost: bool) -> Result<(), Refusal> {
        if outermost {
            self.0 = 1;
        } else if self.0 > MAX_TRIES {
            return Err(TOO_LARGE);
        } else {
            self.0 += 1;
        }
        Ok(())
    }
}
