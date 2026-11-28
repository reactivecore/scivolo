object catchfinally:
  def rethrown(): Int =
    try
      try throw new RuntimeException("a")
      catch case e: RuntimeException => throw new IllegalStateException("b")
      finally println("finally after a throwing case")
    catch case e: IllegalStateException => 2

  def caught(): Int =
    try throw new RuntimeException("c")
    catch case e: RuntimeException => 3
    finally println("finally after a case")

  def onlyFinally(): Int =
    try 1
    finally println("finally alone")

  def main(args: Array[String]): Unit =
    println(rethrown())
    println(caught())
    println(onlyFinally())
