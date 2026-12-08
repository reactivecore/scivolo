package sdb.matchtypes

type F[X] = X match
  case Int => String
  case _   => Int

type Elem[X] = X match
  case List[t] => t
  case _ => X

object Uses:
  def f(xs: List[?]): Int = xs match
    case _: List[_] => 1
  val e: Elem[List[Int]] = 1
