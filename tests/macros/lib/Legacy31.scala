package legacy31

import scala.quoted.*

class Env(val n: Int)
class Only(using val env: Env)
class Poly[A](using val a: A)
class Two(using val env: Env)(using val s: String)
class Mixed(using val env: Env)(val i: Int)
class Secondary(val i: Int):
  def this()(using e: Env) = this(e.n)
class Sub(using e: Env) extends Only

class Recorder(using q: Quotes):
  import q.reflect.*
  def apply(x: Expr[Any]): Expr[String] = Expr(x.asTerm.show)

object Calls:
  def sums(using Env, String): String =
    val mixed = new Mixed()(2)
    val nums = List(new Only().env.n, new Poly[Env]().a.n, new Two().env.n, mixed.env.n + mixed.i,
      new Secondary().i, new Sub().env.n, new Only(using new Env(7)).env.n)
    nums.mkString(" ") + new Two().s

  def recordedImpl(x: Expr[Any])(using Quotes): Expr[String] =
    given Env = new Env(1)
    given String = "s"
    '{ ${ new Recorder().apply(x) } + "; " + ${ Expr(sums) } }

  inline def recorded(inline x: Any): String = ${ recordedImpl('x) }

  inline def inlined(using Env, String): String =
    s"${new Only().env.n} ${new Two().s} ${new Mixed()(3).i} ${new Only(using new Env(7)).env.n}"
