// Classes get the values of a trait beside methods of the same names, and the setter of a trait's
// value stores in the field of a narrower type that overrides it.

trait Values:
  var x = 1
  val w = 3
  lazy val l = 5

class Overloads extends Values:
  def x(b: Boolean): Boolean = b
  def w(b: Boolean): Boolean = b
  def l(b: Boolean): Boolean = b

trait Handwritten:
  val x = 3
  var log = ""
  def x_=(i: Int): Unit = log += i

class Assigned extends Handwritten

trait Generic[A](init: A):
  val z: A = init
  val w: A = init

class Text extends Generic[String]("s") { override val z = "over" }
class Number extends Generic[Int](1) { override val z = 2 }
class Numbers extends Generic[Array[Int]](Array(1)) { override val z = Array(5) }

trait Wide { val z: Any = 4 }
class Narrow extends Wide { override val z: Int = 6 }
class Parameter(override val z: Int) extends Wide

@main def Traitvalues(): Unit =
  val overloads = Overloads()
  overloads.x = 4
  println((overloads.x, overloads.w, overloads.l))
  println((overloads.x(true), overloads.w(true), overloads.l(true)))

  val assigned = Assigned()
  assigned.x = 8
  println((assigned.x, assigned.log))

  println((Text().z, Text().w, Number().z, Number().w))
  println((Numbers().z(0), Numbers().w(0)))
  println((Narrow().z, Parameter(8).z))
