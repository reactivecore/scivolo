package q
import scala.quoted.*

object M:
  object Deep:
    def one(using Quotes): Expr[String] =
      val r =
        def in = '{
          class Item(val n: Int) { def self: Item = this; def join(o: Item): Item = new Item(n + o.n) }
          object Obj { class In(val i: Item); def of(i: In): Item = i.i }
          trait Tr { type T; def t(x: T): T; def two(a: Item, b: Obj.In): Int = a.n + b.i.n }
          class Im(val it: Item) extends Tr { type T = Item; def t(x: Item): Item = x.join(it) }
          def loc(is: Array[Item], f: Item => Item): Int = is.map(f).map(_.n).sum
          class Gen[A <: Item](as: Array[A]) { def hd(d: A): A = as.headOption.getOrElse(d); def arr(xs: Array[Array[Item]]): Int = xs.length }
          val i = new Item(1)
          val im = new Im(i)
          List(i.join(i).self.n, Obj.of(new Obj.In(i)).n, im.t(i).n, im.two(i, new Obj.In(i)), loc(Array(i, i), _.join(i)), new Gen(Array(i)).hd(i).n, new Gen(Array(i)).arr(Array(Array(i)))).mkString(" ")
        }
        in
      r
  inline def p: String = ${ Deep.one }
