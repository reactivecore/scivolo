// Variables and values with a `@targetName` keep their initial values and assignments, each its own.

import scala.annotation.targetName

trait Counter:
  @targetName("b") var y = 2
  @targetName("w") val k = y + 1
  def b(x: Int): String = "method b " + x

class Counted extends Counter
class Bumped extends Counter { def bump(): Unit = y += 1 }
class Doubled extends Bumped, Counter { def double(): Unit = y *= 2 }

class Plain:
  @targetName("b") var y = 2
  private[this] var b = "field b"
  def own: String = b

class OneNameValues { @targetName("b") val y = 1; val b = "s" }
class OneNameVariables { @targetName("b") var y = 1; var b = "s" }

trait Abstract:
  @targetName("b") var y: Int
  def up(): Unit = y += 1
trait Concrete extends Abstract { @targetName("b") var y = 4 }
class Implemented extends Abstract { @targetName("b") var y = 5 }
class Inherited extends Concrete

trait Setter:
  @targetName("b") def y: Int
  def y_=(x: Int): Unit
class Variable extends Setter { @targetName("b") var y = 1 }

trait Private1:
  @targetName("b") private var y = 2
  def first: Int = y
  def first_=(x: Int): Unit = y = x
trait Private2:
  @targetName("b") private var y = 20
  def second: Int = y
  def second_=(x: Int): Unit = y = x
class Privates extends Private1, Private2

trait Generic[T](init: T):
  @targetName("b") var y: T = init
class Text extends Generic[String]("i")
class Number extends Generic[Int](7)

trait Swapped1:
  @targetName("b") var a = 1
  @targetName("d") val c = 10
trait Swapped2:
  @targetName("a") var b = 2
  @targetName("c") val d = 20
class Swapped extends Swapped1, Swapped2

@main def Targetnamevars(): Unit =
  val counted = Counted()
  println((counted.y, counted.k, counted.b(0)))
  counted.y = 3
  (counted: Counter).y += 4
  println(counted.y)

  val doubled = Doubled()
  doubled.bump()
  doubled.double()
  println(doubled.y)

  val plain = Plain()
  plain.y = 3
  println((plain.y, plain.own))

  val values = OneNameValues()
  val variables = OneNameVariables()
  variables.y = 5
  variables.b = "t"
  println((values.y, values.b, variables.y, variables.b))

  for a <- List[Abstract](Implemented(), Inherited()) do
    a.up()
    println(a.y)

  val setter: Setter = Variable()
  setter.y = 6
  println(setter.y)

  val privates = Privates()
  privates.first = 3
  println((privates.first, privates.second))
  privates.second = 30
  println((privates.first, privates.second))

  val text = Text()
  val number: Generic[Int] = Number()
  text.y += "j"
  number.y += 1
  println((text.y, number.y))

  val swapped = Swapped()
  swapped.a = 3
  println((swapped.a, swapped.b, swapped.c, swapped.d))
  swapped.b = 4
  println((swapped.a, swapped.b))
