import implicitmacros.*

object MissingGiven {
  def main(args: Array[String]): Unit = println(summon[Only[Int]])
}
