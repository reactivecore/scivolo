import scala.scalajs.js

class Loader(val name: String) {
  js.dynamicImport(println(s"class $name")).`then`[Unit]((_: Unit) => Jsdynamicstmt.next())
}

object Eager {
  val n = 3
  js.dynamicImport(println(s"object $n")).`then`[Unit]((_: Unit) => { new Loader("x"); () })
}

object Jsdynamicstmt {
  def next(): Unit = println("end")

  def main(args: Array[String]): Unit = println(Eager.n)
}
