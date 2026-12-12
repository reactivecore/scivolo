object UnitTests:
  def side(): Unit = print("s ")

  def direct(x: Unit): String =
    List(
      x.isInstanceOf[Unit],
      x.isInstanceOf[AnyVal],
      x.isInstanceOf[Any],
      x.isInstanceOf[Matchable],
      x.isInstanceOf[java.io.Serializable],
      x.isInstanceOf[Object],
      x.isInstanceOf[AnyRef],
      x.isInstanceOf[Comparable[?]],
      x.isInstanceOf[scala.runtime.BoxedUnit],
      x.isInstanceOf[Int]
    ).mkString(" ")

  def effects(): String =
    List(
      side().isInstanceOf[Unit],
      side().isInstanceOf[java.io.Serializable],
      ().isInstanceOf[Unit],
      ().isInstanceOf[Object]
    ).mkString(" ")

  def casts(x: Unit): String =
    val b = x.asInstanceOf[scala.runtime.BoxedUnit]
    val o = x.asInstanceOf[Object]
    s"$b $o"

  def notCalled(x: Unit): (Comparable[?], java.io.Serializable) =
    (side().asInstanceOf[Comparable[?]], x.asInstanceOf[java.io.Serializable])

  def unitP(x: Unit): String = x match
    case v: Unit => s"unit $v"
  def anyValP(x: Unit): String = x match
    case v: AnyVal => s"anyval $v"
  def matchableP(x: Unit): String = x match
    case v: Matchable => s"matchable $v"
  def serP(x: Unit): String = x match
    case v: java.io.Serializable => s"ser $v"
    case _ => "notser"
  def objP(x: Unit): String = x match
    case v: Object => s"obj $v"
    case _ => "notobj"
  def anyRefP(x: Unit): String = x match
    case v: AnyRef => s"anyref $v"
    case _ => "notanyref"
  def cmpP(x: Unit): String = x match
    case v: Comparable[?] => s"cmp $v"
    case _ => "notcmp"

@main def unittypetests(): Unit =
  import UnitTests.*
  println(direct(()))
  println(effects())
  println(casts(()))
  val u = ()
  println(List(unitP(u), anyValP(u), matchableP(u), serP(u), objP(u), anyRefP(u), cmpP(u)).mkString(", "))
