import scala.reflect.Selectable.reflectiveSelectable

trait Named { def name: String = "named" }

class Shape extends Named { def area: Int = 1; def describe(n: Int): String = s"shape $n" }

class Square(side: Int) extends Shape {
  override def area: Int = side * side
  def scale(k: Double): Double = side * k
  def scale(k: Int): Long = side.toLong * k
  def flag(b: Boolean, c: Char): String = s"$b$c"
  def touch(): Unit = println("touched")
}

class Other { def size: Int = 0 }

type Sq = {
  def describe(n: Int): String
  def flag(b: Boolean, c: Char): String
  def touch(): Unit
  def name: String
}

def area(x: Any): Int = x.asInstanceOf[{ def area: Int }].area

def messageOf[T <: AnyRef { def getMessage(): String }](o: T): String = o.getMessage()

@main def structuralcalls(): Unit =
  println(area(new Shape))
  println(area(new Square(4)))
  val sq: Sq = new Square(3)
  println(sq.describe(7))
  println(sq.asInstanceOf[{ def scale(k: Double): Double }].scale(1.5))
  println(sq.asInstanceOf[{ def scale(k: Int): Long }].scale(2))
  println(sq.flag(true, 'x'))
  sq.touch()
  println(sq.name)
  println(("abc": Any).asInstanceOf[{ def length(): Int }].length())
  println(messageOf(new IllegalStateException("boom")))
  try println(area(new Other))
  catch case e: NoSuchMethodException => println(s"NoSuchMethodException: ${e.getMessage}")
  try println(area(null))
  catch case _: NullPointerException => println("NullPointerException")
