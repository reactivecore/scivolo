object O

object Test:
  def withO[X](op: O.type => X): X = op(O)

  val r = withO(c => (x: c.type) => x.toString)
  val s = withO(c => List((x: c.type) => 1))
  val t = r(O)
