/** Checks of assignment operators that are not typed, whose argument defines a value. */
import scala.compiletime.testing.{typeCheckErrors, typeChecks}

@main def failedassignments(): Unit = {
  println(typeChecks("val x = 1; x += { val y = 1; y }"))
  println(typeChecks("var x = 1; x += { val y = 1; y }"))
  println(typeCheckErrors("val x = 1; x += List(1).map { a => val y = a; y }.sum").size)
  println(typeCheckErrors("var x = List(1); x ++= { val y = List(\"a\"); y }").size)
  println(typeChecks("val x = 1; x += (for (i <- List(1); j = i) yield i + j).sum"))
}
