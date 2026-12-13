import scala.reflect.Selectable.reflectiveSelectable

class Two[A, B](val a: A, val b: B)

trait Env:
  type Q
  given num: Int = 5

trait Refining:
  this: Env { type Q = String } =>
  def r: Int = summon[Int]

object wildcardaliases extends Env, Refining:
  type Q = String
  type Both[X, Y] = Y & List[X]
  type Fun[X, Y] = Map[X, Y => Y]
  type First[X] = Two[X, Int]
  type Elems[X, Y] = Both[X, Iterable[Y]]

  trait Holder:
    type H
    val h: H
    def first: First[H] = Two(h, 2)

  def both(x: Both[?, Product]): Int = x.length + x.productArity
  def fun(x: Fun[?, Int]): Int = x.values.head(1)
  def elems(x: Elems[?, Int]): Int = x.length

  def left[T <: AnyRef { def a: Int }, V](x: T & V): Int = x.a
  def applied[F[X] <: AnyRef { def a: X }](x: F[Int]): Int = x.a

  class Box[X](val a: X)

  def main(args: Array[String]): Unit =
    println(both(::(1, List(2))))
    println(fun(Map("a" -> (_ + 3))))
    println(elems(List(1, 2)))
    val f = { val x: Holder = new Holder { type H = Int; val h = 3 }; x.first }
    println(f.a)
    println(r)
    println(left[Two[Int, Int], Any](Two(7, 8)))
    println(applied[Box](Box(9)))
