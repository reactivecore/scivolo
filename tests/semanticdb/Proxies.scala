package sdb8

trait HasApply { def apply(x: Int): Int = x }

class A(x: Int):
  def this() = this(1)
object A extends HasApply

class B(x: Int):
  def this() = this(1)
object B:
  def make = 1

class C
object C:
  def apply(s: String): C = new C

object Holder:
  class In
  class `odd name`
  trait T
  abstract class Abs
  case class CC(i: Int)
  class Shadowed
  val Shadowed = 1
  def g = 1

class Exp
object Exp:
  export Holder.{In, g}
  class Mine
  def h = 2

class Outer:
  class Inner
  object Inner
