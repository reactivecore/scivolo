// refused: the Scala.js primitive `dynamicImport` at tests/js/refused/dynamicimport.scala:10:28
import scala.scalajs.js

object Lazy {
  def value: Int = 42
}

object Main {
  def main(args: Array[String]): Unit = {
    val p = js.dynamicImport(Lazy.value)
    p.`then`[Unit]((v: Int) => println(v))
  }
}
