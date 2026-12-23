import scala.annotation.targetName

object localtargetnames {
  def f(): Int = {
    @targetName("bam") def x1 = 40
    @targetName("bom") val y1 = 2
    x1 + y1
  }

  def main(args: Array[String]): Unit = {
    println(f())
    println(getClass.getDeclaredMethods.map(_.getName).filter(_.startsWith("b")).sorted.mkString(","))
  }
}
