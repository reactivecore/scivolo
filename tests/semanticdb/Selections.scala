package sdbselect

import scala.compiletime.ops.int.+
import scala.quoted.*

object Holder:
  private[Holder] var inner: Int = 0
  def bits(a: Int): Int = (a << 2) | 1
  def same(a: Any, b: Any): Boolean = (a: Any) == (b: Any)
  val applied = ((x: Int) => x + 1).apply(2)
  type Two = 1 + 1
  def one(using Quotes): Expr[Int] = '{ 1 }
  def twice(e: Expr[Int])(using Quotes): Expr[Int] = '{ $e + $e }
