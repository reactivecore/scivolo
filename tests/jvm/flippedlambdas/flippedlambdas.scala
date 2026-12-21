trait Source[+A]
class Events[+A] extends Source[A]
class Values[+A] extends Source[A]

class Strategy[-Outer[_], -Inner[_], +Out[_]](val name: String)

trait LowPriority:
  implicit val any: Strategy[Source, [A] =>> Events[A] | Values[A], Source] = new Strategy("any")
object Strategies extends LowPriority:
  implicit val events: Strategy[Source, Events, Events] = new Strategy("events")
  implicit val values: Strategy[Values, Values, Values] = new Strategy("values")

import Strategies.*

def flatten[O[+_] <: Source[?], I[_], R[_]](outer: O[Int], inner: I[Int])(implicit s: Strategy[O, I, R]): String =
  s.name

@main def flippedlambdas(): Unit =
  println(flatten(new Events[Int], new Events[Int]))
  println(flatten(new Values[Int], new Values[Int]))
  println(flatten(new Events[Int], new Values[Int]))
