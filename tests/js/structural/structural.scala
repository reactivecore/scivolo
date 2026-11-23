import scala.reflect.Selectable.reflectiveSelectable

class Point(val x: Int, val label: String) {
  def moved(dx: Int, prefix: String): String = s"$prefix${x + dx}"
  def twice(d: Double): Double = d * 2
}

object Structural {
  def describe(p: { val x: Int; val label: String }): String = s"${p.label}=${p.x}"
  def move(p: { def moved(dx: Int, prefix: String): String }): String = p.moved(3, "at ")
  def twice(p: { def twice(d: Double): Double }): Double = p.twice(1.5)

  def main(args: Array[String]): Unit = {
    val p = new Point(4, "p")
    println(describe(p))
    println(move(p))
    println(twice(p))
  }
}
