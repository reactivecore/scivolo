class Sub(p: AnyRef):
  def t(x: Any): Int = x match
    case _: (p.type | String) => 1
    case _ => 2

class Both(p: AnyRef, q: AnyRef):
  def t(x: Any): String = x match
    case _: (p.type & AnyRef) => "p"
    case List(_: (q.type | Int)) => "q"
    case _ => "other"

@main def unionparamtests(): Unit =
  val s = new Sub(Nil)
  println((s.t("b"), s.t(1), s.t(Nil)))
  val b = new Both(Nil, None)
  println(List[Any](Nil, List(None), List(3), List("x")).map(b.t))
