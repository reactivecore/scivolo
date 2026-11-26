package p

trait Base
trait Selfie
class Ann extends scala.annotation.StaticAnnotation
class TypeAnn extends scala.annotation.StaticAnnotation

object Ext:
  def unapply(i: Int): Option[Int] = Some(i)

case class CC(i: Int)

sealed trait S
case class S1() extends S
case class S2() extends S

class Classy
class Thrown extends Exception
