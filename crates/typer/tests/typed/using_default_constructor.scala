abstract class D(using y: Int = 9)
class D1 extends D
class D2 extends D()
class F(using y: Int = 9)
object Test {
  val f = new F()
  def m(using y: Int = 9)(): Int = y
  val n = m()
}
