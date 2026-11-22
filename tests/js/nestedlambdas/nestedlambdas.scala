class Outer(val base: Int):
  class Inner(val v: Int):
    def sum: Int = base + v
  class Mid:
    val mk = (k: Int) => new Inner(k)

object Top:
  val k = 1
  object Deeper:
    val m = 2
    def d = List(1).map(_ * k)
    def e = List(1).map(x => Top.this.k + Deeper.this.m + x)

object Nestedlambdas:
  def main(args: Array[String]): Unit =
    val o = Outer(10)
    println(new o.Mid().mk(5).sum)
    println(Top.Deeper.d)
    println(Top.Deeper.e)
