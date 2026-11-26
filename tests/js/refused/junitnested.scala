// refused: a nested JUnit test class on Scala.js
//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.22.0
import org.junit.Test

object Suites {
  class NestedTests {
    @Test def nested(): Unit = ()
  }
}
