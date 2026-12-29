//> using options -experimental
import scala.language.experimental.saferExceptions

type Picked[X] = X match
  case Int => Int ?=> Int
  case String => String ?=> String

trait Forms:
  def matched(x: Int): Picked[Int] = x * summon[Int]
  def unit(x: Int): Int ?=> Unit = print(x + summon[Int])
  def dependent(x: Int): (s: String) ?=> List[s.type] = s ?=> List(s)

trait Accessing extends Forms:
  override def unit(x: Int): Int ?=> Unit = super.unit(x + 1)

class Failed extends Exception

class Checked:
  def f(x: Int): Int throws Failed = if x < 0 then throw Failed() else x
  def g[A](a: A): A throws Failed = a
