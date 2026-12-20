import scala.quoted.*
import scala.collection.mutable.{Growable, Set}

object Macros {
  inline def go[T](e: T): T = ${ impl[T]('e) }
  def grow[G <: Growable[V]: Type, V: Type](x: Expr[G])(using Quotes): Expr[Unit] = '{ $x.clear() }
  def gen[B: Type, C: Type](e: Expr[B], read: Quotes ?=> Expr[B] => Expr[Unit], d: Expr[C])(using Quotes): Expr[C] =
    '{ val x: B = $e; ${ read('x) }; $d }
  def impl[T: Type](e: Expr[T])(using Quotes): Expr[T] = {
    import quotes.reflect.*
    TypeRepr.of[T].typeArgs.head.asType match
      case '[t1] =>
        val d = e.asInstanceOf[Expr[T & Set[t1]]]
        gen(d, x => grow(x), d).asInstanceOf[Expr[T]]
  }
}
