package legacy

import scala.quoted.*

trait Foo:
  def n: Int

object Pick:
  inline def m: Int = ${ mImpl }
  def mImpl(using Quotes): Expr[Int] = Expr.summon[Foo] match
    case Some(f) => '{ $f.n }
    case None => Expr(-1)
