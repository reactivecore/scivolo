//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.23.0
import org.junit.Test

class PositionalTests {
  @Test(classOf[IllegalStateException]) def positional(): Unit = throw new IllegalStateException // error
}
