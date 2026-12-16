//> using dep org.scala-native::test-interface-sbt-defs::0.5.13

object sbtdefs {
  def main(args: Array[String]): Unit = {
    println(new sbt.testing.SuiteSelector)
    println(new sbt.testing.TestSelector("t").testName())
  }
}
