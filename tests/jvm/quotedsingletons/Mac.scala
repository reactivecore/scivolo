import scala.quoted.*

object M:
  inline def p[V](v: V): String = ${ pI[V]('v) }
  def pI[V: Type](v: Expr[V])(using Quotes): Expr[String] = '{
    class Item(val v: V)
    class Box { def two[T <: V](a: T)(b: a.type): String = "two"; def three(a: V)(b: a.type, i: Item): String = "three"; def four(i: Item)(j: i.type): String = "four"
      def five(i: Item, v: V): V = i.v }
    val x: V = $v
    val i = new Item(x)
    new Box().two[V](x)(x) + new Box().three(x)(x, i) + new Box().four(i)(i) + new Box().five(i, x)
  }
