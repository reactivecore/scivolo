import scala.scalajs.js

class JslocalctorsTest {
  def repeated(): Unit = {
    class OverloadedConstructorWithRepeatedParameters(xs: Int*) extends js.Object {
      def this(y: String, ys: String*) = this(y.length +: ys.map(_.length)*)
      def sum: Int = xs.sum
    }
    println(new OverloadedConstructorWithRepeatedParameters(1, 2, 4).sum)
    println(new OverloadedConstructorWithRepeatedParameters("ab", "c").sum)
  }

  def captured(): Unit = {
    class OverloadedConstructorWithOuterContextOnly(val x: Int) extends js.Object {
      def this(y: String) = this(y.length)
    }
    val z = (() => 5)()
    class OverloadedConstructorWithValCapture(val x: Int) extends js.Object {
      def this(y: String) = this(z)
    }
    println(new OverloadedConstructorWithOuterContextOnly("abc").x)
    println(new OverloadedConstructorWithValCapture(1).x)
    println(new OverloadedConstructorWithValCapture("abc").x)
  }
}

object jslocalctors {
  def main(args: Array[String]): Unit = {
    new JslocalctorsTest().repeated()
    new JslocalctorsTest().captured()
  }
}
