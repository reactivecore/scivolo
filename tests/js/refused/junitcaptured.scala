// refused: Suites$LocalTests$1 without the constructor a JUnit bootstrapper calls
//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.23.0
import org.junit.Test

object Suites {
  def make(n: Int): Any = {
    class LocalTests {
      @Test def local(): Unit = assert(n > 0)
    }
    new LocalTests
  }
}
