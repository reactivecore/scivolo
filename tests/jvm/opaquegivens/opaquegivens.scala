import scala.compiletime.testing.typeCheckErrors

object opaquegivens:
  def main(args: Array[String]): Unit =
    typeCheckErrors("val x: Int = \"\"").foreach(e => println(e.message))
    typeCheckErrors("val x: List[Int] = 1L").foreach(e => println(e.message))
