sealed trait PtcResult[+A]
case class PtcSuccess[T](value: T, path: String = "") extends PtcResult[T]
case class PtcError(msg: String) extends PtcResult[Nothing]
case class PtcBox[T](v: T)

object patterntypecases {
  def step(o: String): PtcResult[String] = PtcSuccess(o)

  def copied(js: Any) =
    js match {
      case o: String =>
        step(o) match {
          case s @ PtcSuccess(_: String, _) => s.copy(path = "here")
          case e                            => e
        }
      case _ => PtcError("expected")
    }

  def explicitBind(r: PtcResult[String]) =
    r match {
      case s: PtcSuccess[t] => s.copy(path = "x")
      case e                => e
    }

  def boxed(r: PtcResult[String]) = {
    val b = r match {
      case s @ PtcSuccess(_: String, _) => PtcBox(s.value)
      case _                            => PtcBox("none")
    }
    b
  }

  def main(args: Array[String]): Unit = {
    println(copied("a"))
    println(copied(1))
    println(explicitBind(step("b")))
    println(boxed(step("c")))
  }
}
