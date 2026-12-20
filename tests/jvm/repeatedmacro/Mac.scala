package rm

import scala.collection.immutable
import scala.quoted.*

object Mac:
  type U = Int
  def size(xs: Seq[U]): Int = xs.size
  def iterable(xs: Iterable[U]): Int = xs.sum
  def immutableIterable(xs: immutable.Iterable[U]): Int = xs.sum
  def varargs(xs: U*): Int = xs.sum
  def list[A](xs: Seq[A]): List[A] = xs.toList
  def pick(xs: Seq[U]): String = "seq"
  def pick(x: Int): String = "int"

  inline def asSeq(inline xs: U*): Int = ${ asSeqImpl('xs) }
  inline def notInline(xs: U*): Int = ${ asSeqImpl('xs) }
  def asSeqImpl(xs: Expr[Seq[U]])(using Quotes): Expr[Int] = '{ Mac.size($xs) }

  inline def asIterable(inline xs: U*): Int = ${ asIterableImpl('xs) }
  def asIterableImpl(xs: Expr[Seq[U]])(using Quotes): Expr[Int] =
    '{ Mac.iterable($xs) * 10 + Mac.immutableIterable($xs) }

  inline def passedOn(inline xs: U*): Int = ${ passedOnImpl('xs) }
  def passedOnImpl(xs: Expr[Seq[U]])(using Quotes): Expr[Int] = '{ Mac.varargs($xs*) }

  inline def generic[A](inline xs: A*): List[A] = ${ genericImpl[A]('xs) }
  def genericImpl[A: Type](xs: Expr[Seq[A]])(using Quotes): Expr[List[A]] = '{ Mac.list($xs) }

  inline def members(inline xs: U*): String = ${ membersImpl('xs) }
  def membersImpl(xs: Expr[Seq[U]])(using Quotes): Expr[String] = '{
    val inferred = $xs
    val typed: Seq[U] = $xs
    Mac.pick($xs) + inferred.map(_ + 1) + typed.headOption + $xs.length
  }

  inline def nested(inline xs: U*): Int = asSeq(xs*)
