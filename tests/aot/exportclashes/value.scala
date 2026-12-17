import scala.scalanative.unsafe.*

object value {
  @exported val v: CInt = 1
  def main(args: Array[String]): Unit = println(v)
}
