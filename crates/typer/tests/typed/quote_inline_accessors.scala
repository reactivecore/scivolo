package p

import scala.quoted.*

trait IsU[T]

object IsU:
  private val singleton: IsU[Any] = new IsU[Any] {}
  private def one(using Quotes): Expr[Int] = Expr(1)

  transparent inline given derived[T]: IsU[T] = ${ deriveImpl[T] }

  private def deriveImpl[T: Type](using Quotes): Expr[IsU[T]] =
    def local = '{ IsU.singleton }
    '{ ${ one } + 1; $local.asInstanceOf[IsU[T]] }
