//> using options -experimental
import scala.language.experimental.saferExceptions

type Ctx[A] = String ?=> A

trait Plain:
  def a: Int ?=> Int = summon[Int] + 1
  def b(x: Int): Int ?=> Int = x + summon[Int]
  def nested(x: Int): Int ?=> String ?=> Int = x + summon[Int] + summon[String].length
  def alias: Ctx[Int] = summon[String].length
  def unit: Long ?=> Unit = println(summon[Long])
  val value: Int ?=> Int = summon[Int] * 2
  lazy val late: Int ?=> Int = summon[Int] * 3

trait Stacked extends Plain:
  override def b(x: Int): Int ?=> Int = super.b(x) * 10
  override def nested(x: Int): Int ?=> String ?=> Int = super.nested(x) + 100

class Concrete extends Stacked

trait Declared[T]:
  def d: Int ?=> Int
  def g(x: Int): T

trait Sam:
  def run(x: Int): Int
  def running(x: Int): Int ?=> Int = run(x) + summon[Int]

trait Inlined extends Plain:
  inline def twice(x: Int): Int ?=> Int = b(x) + b(x)

class Failed extends Exception
class Late extends Exception

object Throwing:
  def f(x: Int): Int throws Failed = if x < 0 then throw Failed() else x
  def two(x: Int): Int throws Failed | Late = if x == 0 then throw Late() else f(x)

trait Checked:
  def c(x: Int): Int throws Failed = Throwing.f(x) + 1

trait CheckedMore extends Checked:
  override def c(x: Int): Int throws Failed = super.c(x) * 2
