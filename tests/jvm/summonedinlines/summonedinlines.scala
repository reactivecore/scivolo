import lib.Macros.codecName

object summonedinlines:
  def main(args: Array[String]): Unit =
    println(codecName[List[Int]])
    println(codecName[List[Double]])
    println(codecName[Option[Int]])
    println(codecName[Double])
