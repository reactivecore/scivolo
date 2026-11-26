// refused: a JUnit test class nested in a class on Scala.js
//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.22.0
import org.junit.Test

class Holder {
  class InnerTests {
    @Test def inner(): Unit = ()
  }
}
