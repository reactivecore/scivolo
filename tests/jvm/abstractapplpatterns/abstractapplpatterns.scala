import scala.compiletime.ops.int.S

type Elem[N <: Int, H] = N match
  case 0     => H
  case S[n1] => String

def elem[N <: Int, H](n: N, head: H): Elem[N, H] = n match
  case _: 0     => head
  case _: S[n1] => "more"

type F[X]

def f(x: Any): Any = x match
  case y: F[Int] => y
  case _         => "no"

def g[G[_]](x: Any): G[Int] = x match
  case y: G[Int] => y
  case _         => ???

object Test:
  def main(args: Array[String]): Unit =
    println(elem(0, 5))
    println(elem(1, 5))
    println(f(1))
    println(g[List](List(2)))
