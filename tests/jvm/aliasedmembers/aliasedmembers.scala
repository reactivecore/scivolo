trait Aliasing[A] { type T = A; def id(t: T): T = t }
trait Table[A] { object inner extends Aliasing[A]; type W = inner.T; def wrapped(w: W): W = w }
object names extends Table[String]

class Uses { def length(q: Query, w: names.W): Int = q.same(w).length }
class Query { def same(w: names.W): names.W = w }

object aliasedmembers {
  def main(args: Array[String]): Unit = {
    println(new Uses().length(new Query, "abc"))
    println(names.wrapped("abcd").length)
    println(names.inner.id("abcde").length)
  }
}
