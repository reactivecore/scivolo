import scala.deriving.Mirror
import scala.compiletime.testing.{typeCheckErrors, typeChecks}
case class Foo(x: Int, s: String)
case class Bar(a: Any, b: Any)
object typechecksmirrorelems {
  def main(args: Array[String]): Unit = {
    println(typeChecks("summon[Mirror.ProductOf[Foo] { type MirroredElemTypes = (Int, Int) }]"))
    println(typeChecks("summon[Mirror.ProductOf[Foo] { type MirroredElemTypes = (Int, String) }]"))
    typeCheckErrors("summon[Mirror.ProductOf[Foo] { type MirroredElemLabels = (\"x\", \"t\") }]")
      .foreach(e => println(e.message))
    typeCheckErrors("summon[Mirror.ProductOf[Foo]].fromProductTyped((1, 2))").foreach(e => println(e.message))
    typeCheckErrors("summon[Mirror.ProductOf[Foo]].fromProductTyped(Bar(1, \"\"))").foreach(e => println(e.message))
  }
}
