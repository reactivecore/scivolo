import scala.annotation.targetName

object localtargetnames {
  def f(): Int = {
    @targetName("bam") def x1 = 40
    @targetName("bom") val y1 = 2
    x1 + y1
  }

  def g(k: Int): Int = {
    @targetName("bom") val y1 = 2
    @targetName("lz") lazy val z = k + 1
    @targetName("vv") var w = 0
    @targetName("cap") def c(i: Int) = i + y1 + w
    w += 1
    c(1) + z
  }

  def main(args: Array[String]): Unit = {
    println(f())
    println(g(3))
    val methods = getClass.getDeclaredMethods.filter(m => Set('b', 'c', 'l').contains(m.getName.head))
    for m <- methods.sortBy(_.getName) do
      println(m.getName + m.getParameters.map(_.getName).mkString("(", ",", ")"))
  }
}
