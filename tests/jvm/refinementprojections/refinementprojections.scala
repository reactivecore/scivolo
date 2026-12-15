class Mapper[A, B, R](val name: String)

object DSL:
  type arg[B1, P1] = {
    type to[BR, PR] = Mapper[B1, BR, PR]
    type arg[B2, P2] = { type to[BR, PR] = Mapper[(B1, B2), BR, PR] }
  }

trait Ext[B1, P1]:
  protected type o = DSL.arg[B1, P1]
  def ===[P2, R](e: P2)(implicit om: o#arg[B1, P2]#to[Boolean, R]): String = om.name

trait A:
  type G[+X]

object Test:
  type R = { type G[+X] }
  def up(x: R#G[String]): R#G[Any] = x
  def isNull(a: A)(x: a.G[Any]): Boolean = x == null

  implicit def mapper[A, R]: Mapper[A, Boolean, R] = new Mapper("found")

  def main(args: Array[String]): Unit =
    println(new Ext[Int, Int] {}.===("x"))
    println(up(null.asInstanceOf[R#G[String]]) == null)
    println(isNull(new A { type G[+X] = String })("x"))
