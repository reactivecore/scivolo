import scala.scalajs.js

object Main {
  def main(args: Array[String]): Unit = {
    val o = new innerlib.Outer(1)
    println(new o.Inner(2).sum())
    val s = new innerlib.ScalaOuter(10)
    println(new s.Inner(5).sum())
    val so = new innerlib.SubOuter(100)
    println(new so.Inner(1).sum())
    class Extending extends o.Inner(3)
    println(new Extending().sum())
    class ExtendingScala extends s.Inner(4)
    println(new ExtendingScala().sum())
  }
}
