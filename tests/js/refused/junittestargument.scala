// refused: the argument is an unsupported argument for the JUnit @Test annotation in this position
//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.22.0
import org.junit.Test

class PositionalTests {
  @Test(classOf[IllegalStateException]) def positional(): Unit = throw new IllegalStateException
}
