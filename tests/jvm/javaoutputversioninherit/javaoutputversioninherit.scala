//> using options -java-output-version 17
import java.util.ArrayList

class Mine extends ArrayList[Int]:
  def firstOr(d: Int) = if isEmpty then d else get(0)

object javaoutputversioninherit:
  def main(args: Array[String]): Unit =
    val m = new Mine
    m.add(3)
    println(m.firstOr(0))
