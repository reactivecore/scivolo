object Test {
  abstract class ExprBase { s =>
    type A
  }

  def castTest2(e1: ExprBase { type A = Int })(e2: e1.type)(x: e1.A): e2.A = x
}
