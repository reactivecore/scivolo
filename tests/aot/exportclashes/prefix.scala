import scala.scalanative.unsafe.*

object prefix {
  @exported("scivolo_aot_enter_managed") def clash(): CInt = 7

  def main(args: Array[String]): Unit = println(clash())
}
