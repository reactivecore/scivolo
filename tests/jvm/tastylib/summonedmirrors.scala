import scala.deriving.Mirror

sealed trait S
case class A(i: Int) extends S
case object B extends S
object S

object Summoned:
  val m = summon[Mirror.SumOf[S]]
  val o = m.ordinal(B)
