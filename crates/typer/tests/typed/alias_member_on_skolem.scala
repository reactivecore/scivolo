trait Candidate[-R] { type OutP }
given [P] => Candidate[Option[P]] { type OutP = P }

def out[L](l: L)(using c: Candidate[L]): Option[c.OutP] = ???

val x: Option[Boolean] = ???
val z = out(x)
