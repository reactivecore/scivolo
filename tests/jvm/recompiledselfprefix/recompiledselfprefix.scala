package q
trait Fac:
  def make: Int = 1
object Fac extends Base:
  class Delegate extends Fac
@main def recompiledselfprefix(): Unit = println(Fac.make)
