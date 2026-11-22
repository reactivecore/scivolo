//> using options -Yexplicit-nulls

import maybe.Maybe

object Nullable:
  val plain: String = Maybe.plain()
  val maybe: String = Maybe.maybe()
