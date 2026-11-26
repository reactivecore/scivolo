package viewscope

case class Sample(x: Int, y: Int)

object Viewscopeonce {
  def main(args: Array[String]): Unit = {
    val pair: Path[Sample, (Int, Int)] = (Path.leaf[Sample, Int]("x"), Path.leaf[Sample, Int]("y"))
    println(pair.name)
  }
}
