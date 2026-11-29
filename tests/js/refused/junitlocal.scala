// refused: a local JUnit test class on Scala.js
//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.23.0
import org.junit.Test

object Suites {
  def make(): Any = {
    class LocalTests {
      @Test def local(): Unit = ()
    }
    new LocalTests
  }
}
