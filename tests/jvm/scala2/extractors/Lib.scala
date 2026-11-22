package extractors

sealed trait Expr
case class Num(n: Int) extends Expr
case class Add(l: Expr, r: Expr) extends Expr
case class Name(s: String) extends Expr
case class Pair[A, B](a: A, b: B)
case class Many(xs: Int*)
case class Prefixed(p: String, rest: String*)
case class Meter(v: Double) extends AnyVal
case object Zero extends Expr
case class Empty()

object Holder {
  case class Inner(k: Int)
}
