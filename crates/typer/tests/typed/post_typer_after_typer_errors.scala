trait T
class C
object Main {
  def f[A <: C]: C = new A
  val t = new T
  val x: Int = "no"
}
