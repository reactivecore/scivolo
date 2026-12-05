import scala.quoted.*

object NestedQuotes:
  def id(e: Expr[Int]): Expr[Int] = e

  def nested(using Quotes): Expr[Int] = '{
    val x = ${
      id('{
        sealed trait S
        object P extends S
        object Q extends S
        (Q: S) match
          case P => 1
          case Q => 2
      })
    }
    x + 1
  }
