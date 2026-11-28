package legacy

import scala.quoted.*

trait Foo:
  def n: Int

object Pick:
  inline def m: Int = ${ mImpl }
  def mImpl(using Quotes): Expr[Int] = Expr.summon[Foo] match
    case Some(f) => '{ $f.n }
    case None => Expr(-1)

object Types:
  inline def listOf[T](using inline q: Quotes): Type[List[T]] = ${ listOfImpl[T] }
  def listOfImpl[T: Type](using Quotes): Expr[Type[List[T]]] =
    val t = Expr.summon[Type[List[T]]].get
    '{ $t }
