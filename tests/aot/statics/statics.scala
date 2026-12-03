import scala.annotation.static
import scala.scalanative.reflect.Reflect
import scala.scalanative.reflect.annotation.EnableReflectiveInstantiation

class Field
object Field:
  @static val x = 1

class Method
object Method:
  @static private val x = "y"
  @static def f: String = x

trait Tr
object Tr:
  @static val x = 3.5

class Unused
object Unused:
  @static val x = { println("unused"); 1 }

class CycleA
object CycleA:
  @static val x: Int = CycleB.x + 1

class CycleB
object CycleB:
  @static val x: Int = CycleA.x + 1

@EnableReflectiveInstantiation
class ByName:
  override def toString = "by name"

@main def statics(): Unit =
  println("main")
  println(Field.x)
  println(Method.f)
  println(Tr.x)
  println(CycleA.x)
  println(CycleB.x)
  println(Reflect.lookupInstantiatableClass("ByName").map(_.newInstance()))
