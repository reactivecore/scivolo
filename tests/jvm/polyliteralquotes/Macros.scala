import scala.quoted.*

trait Key { type Value; def value: Value }
object IntKey extends Key { type Value = Int; def value: Int = 5 }

/** Quotes that apply polymorphic function literals. */
object PolyLiterals {
  def printed(using Quotes): Expr[Unit] = '{ ([V] => (v: V) => println(v)).apply[Int](2) }
  def second(using Quotes): Expr[Int] = '{ ([V] => (v: V, w: V) => w).apply[Int](2, 3) }
  def wrapped(using Quotes): Expr[Int] = '{ ([V] => (v: V) => List(v)).apply[Int](2).head }
  def swapped(using Quotes): Expr[(List[String], Int)] =
    '{ ([V, W] => (v: V, w: List[W]) => (w, v)).apply[Int, String](2, List("a")) }
  def bound(using Quotes): Expr[Int] = '{ val p = [V] => (v: V) => v; p[Int](4) + p.apply[Int](5) }
  def argument[T: Type](x: Expr[T])(using Quotes): Expr[T] = '{ ([V] => (v: V) => v).apply[T]($x) }
  def converted(using Quotes): Expr[Long] = '{ ([V <: AnyVal] => (v: V) => v).apply[Long](2) }
  def higherKinded(using Quotes): Expr[Int] = '{ ([F[_]] => (v: F[Int]) => v).apply[Option](Some(3)).get }
  def curried(using Quotes): Expr[String] = '{ ([V] => (v: V) => (w: V) => s"$v$w").apply[Int](2)(3) }
  def singleton(using Quotes): Expr[Int] = '{ ([V <: Key] => (v: V) => v).apply[IntKey.type](IntKey).value }
}

inline def printed: Unit = ${ PolyLiterals.printed }
inline def second: Int = ${ PolyLiterals.second }
inline def wrapped: Int = ${ PolyLiterals.wrapped }
inline def swapped: (List[String], Int) = ${ PolyLiterals.swapped }
inline def bound: Int = ${ PolyLiterals.bound }
inline def argument[T](x: T): T = ${ PolyLiterals.argument('x) }
inline def converted: Long = ${ PolyLiterals.converted }
inline def higherKinded: Int = ${ PolyLiterals.higherKinded }
inline def curried: String = ${ PolyLiterals.curried }
inline def singleton: Int = ${ PolyLiterals.singleton }
