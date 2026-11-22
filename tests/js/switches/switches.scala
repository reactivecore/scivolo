object Switches {
  var log = ""

  def single(i: Int): String = (i: @annotation.switch) match {
    case 4 => "four"
    case _ => "other"
  }

  def singleString(s: String): Int = s match {
    case "x" => 1
    case _   => 0
  }

  def nulls(s: String): Int = s match {
    case null        => -1
    case "a" | "b"   => 1
    case "c"         => 2
    case _           => 0
  }

  def stat(i: Int): Unit = i match {
    case 1 => log = log + "one "
    case 2 => log = log + "two "
    case _ => log = log + "many "
  }

  def guarded(i: Int): Int = i match {
    case n if n > 5 => 1
    case _          => 0
  }

  def fails(i: Int): Int = i match {
    case 1 => throw new IllegalArgumentException("one")
    case 2 => throw new IllegalStateException("two")
    case _ => throw new RuntimeException("other")
  }

  def main(args: Array[String]): Unit = {
    println(single(4))
    println(single(5))
    println(singleString("x"))
    println(singleString("y"))
    println(nulls(null))
    println(nulls("b"))
    println(nulls("c"))
    println(nulls("d"))
    stat(1)
    stat(2)
    stat(3)
    println(log)
    println(guarded(7))
    println(guarded(2))
    for (i <- 1 to 3) {
      try println(fails(i))
      catch { case e: RuntimeException => println(e.getMessage) }
    }
  }
}
