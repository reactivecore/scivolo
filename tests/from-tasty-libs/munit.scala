import munit.Assertions.*

object MunitMain:
  def main(args: Array[String]): Unit =
    val xs = List(1, 2)
    assert(clue(xs).size == 2)
    val e = intercept[munit.FailException](assert(clue(xs).isEmpty))
    e.getMessage.linesIterator.filter(_.trim.startsWith("xs:")).foreach(println)
    println(compileErrors("val x: Int = 1").isEmpty)
