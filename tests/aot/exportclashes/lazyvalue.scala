import scala.scalanative.unsafe.*

object lazyvalue {
  @exportAccessors lazy val v: CInt = 1
  def main(args: Array[String]): Unit = println(v)
}
