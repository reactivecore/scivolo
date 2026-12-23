import arrays.*

class Sub extends Base { def arrInter(xs: Array[B & A]): String = "arrInter " + xs.length }

object Inter {
  def main(args: Array[String]): Unit = {
    val ab: B & A = new A with B {}
    val b: Base = new Sub
    println(b.arrInter(Array(ab)))
  }
}
