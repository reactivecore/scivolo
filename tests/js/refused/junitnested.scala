// refused: a JUnit test class nested in a class or trait
//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.23.0
import org.junit.Test

class Suites {
  class NestedTests {
    @Test def nested(): Unit = ()
  }
}
