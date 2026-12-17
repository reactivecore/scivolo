import scala.scalanative.unsafe.*

object method {
  @exportAccessors def f(): CInt = 1
  def main(args: Array[String]): Unit = println(f())
}
