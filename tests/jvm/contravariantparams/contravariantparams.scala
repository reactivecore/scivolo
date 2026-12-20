// Parameter types of functions inferred from a type parameter with a lower bound.
class Name[T](val text: String)
trait Fallback:
  given any: Name[Any] = Name("Any")
object Name extends Fallback:
  given string: Name[String] = Name("String")
trait Sink[-A]

def function[T >: String](f: (T => Int) => Int)(using n: Name[T]): String = n.text
def sink[T >: String](f: Sink[T] => Int)(using n: Name[T]): String = n.text
def plain[T >: String](f: T => Int)(using n: Name[T]): String = n.text
def both[T >: String](f: (T => T) => Int)(using n: Name[T]): String = n.text
def argument[T](a: T, f: (T => Int) => Int)(using n: Name[T]): String = n.text

@main def contravariantparams(): Unit =
  println(function(x => 1))
  println(sink(x => 1))
  println(plain(x => 1))
  println(both(x => 1))
  println(argument("a", x => 1))
