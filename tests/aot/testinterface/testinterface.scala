//> using dep org.scalameta::munit::1.3.6

object testinterface {
  def main(args: Array[String]): Unit = {
    val framework = new munit.Framework
    println(framework.name())
  }
}
