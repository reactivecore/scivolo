package ctorlambdas

class M:
  var c = 0
  def f(n: Int) =
    def g(x: Int) = x + n
    new AnyRef { List(1).foreach(x => c = g(x)) }

class MatchType(val k: Int):
  private var ctx: List[Int] = Nil

  def reduced(scale: Int): List[Int] =
    def info(x: Int): Int = x * scale + k
    new AnyRef { List(1, 2).foreach(x => ctx = info(x) :: ctx) }
    ctx

object O:
  var s = 0
  def e(n: Int): Int =
    def info(x: Int): Int = x + n
    new AnyRef { List(1).foreach(x => s += info(x)) }
    s

trait Gen[T](val init: T):
  def collect(n: Int, f: T => T): List[T] =
    var out = List.empty[T]
    def push(x: T): Unit = out = x :: out
    new AnyRef { List.fill(n)(0).foreach(_ => push(f(out.headOption.getOrElse(init)))) }
    out
