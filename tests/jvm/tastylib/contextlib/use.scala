object Use:
  def main(args: Array[String]): Unit =
    given String = "abc"
    given Long = 10L
    println(ctxlib.Lib.plain(1))
    println(ctxlib.Lib.twice(1))
