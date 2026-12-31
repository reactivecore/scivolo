// Refinements with the lower bound `Null`, which conforms to the upper bound for some type arguments.
trait S { type St; def get: St }
type Bo[T] = S { type St >: Null <: T }
def f(b: Bo[String]): String = b.get
def g[T](b: Bo[T]): T = b.get
def none(b: Bo[String]): b.St = null
class Str extends S { type St = String; def get = "x"; def is(x: String) = x == "a" }
@main def refinementbounds(): Unit =
  println(f(new S { type St = String; def get = "x" }))
  println(g(Str()))
  println(none(Str()))
  println(g[AnyRef](Str()))
