// The companion of a local sealed trait: its mirror's `ordinal` reaches the object through its
// lifted accessor, so the object's class keeps the lazy reference before its lazy-value handles.
object localcompanionlazy {
  def g: String = {
    sealed trait S
    object S { case object O extends S }
    S.O.toString
  }

  def h: Int = {
    sealed trait T
    object T {
      case class C(i: Int) extends T
      case object O extends T
    }
    val m = summon[scala.deriving.Mirror.SumOf[T]]
    m.ordinal(T.C(1)) * 10 + m.ordinal(T.O)
  }

  def main(args: Array[String]): Unit = println(s"$g $h")
}
