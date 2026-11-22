import language.experimental.erasedDefinitions

object Erasedparams:
  def plain(erased x: Int, y: String): String = y + "!"

  def main(args: Array[String]): Unit =
    println(plain(1, "hi"))
