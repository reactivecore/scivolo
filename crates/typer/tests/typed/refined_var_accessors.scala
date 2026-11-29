object RefinedVarAccessors {
  type A = Any { var x: Int }
  val f: Any { var i: Int } = new AnyRef { var i: Int = 0 }
  def h = summon[Any { def x: Int; def x_=(x: Int): Unit } <:< A]
}
