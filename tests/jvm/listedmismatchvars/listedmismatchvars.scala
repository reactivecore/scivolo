import scala.compiletime.testing.typeCheckErrors

object listedmismatchvars {
  class Setter[A, B]
  class Getter[A, B]
  def withList[C](o: List[Setter[Int, C]]): Int = 1
  val other = new Getter[Int, Int]
  def main(args: Array[String]): Unit = {
    typeCheckErrors("withList(List(other))").foreach(e => println((e.message, e.column)))
    typeCheckErrors("val a: Int = scala.collection.mutable.ListBuffer(1)").foreach(e => println((e.message, e.column)))
  }
}
