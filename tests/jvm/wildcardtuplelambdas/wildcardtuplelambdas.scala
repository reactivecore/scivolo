type Row = (a: Int, b: String)

def tuple(f: Function1[? >: (Int, String), Int]): Int = f((1, "xx"))
def named(f: Function1[? >: Row, Int]): Int = f((a = 1, b = "xx"))
def both(f: Function1[? >: (Int, String) <: (Any, Any), ? <: Any]): Any = f((1, "xx"))
def context(f: ContextFunction1[? >: (Int, String), Int]): Int = f(using (1, "xx"))
def generic[A, B](a: A)(f: Function1[? >: A, ? <: B]): B = f(a)
def upper[F >: Null <: Function1[? >: (Int, String), Int]](f: F): Int = f((1, "xx"))

class Members:
  def m(f: Function1[? >: (Int, String), Int]): String = s"member ${f((1, "xx"))}"
extension (m: Members) def m(f: (Int, String) => Int): String = "extension"

def plus(a: Int, b: String): Int = a + b.length

@main def wildcardtuplelambdas =
  println(tuple((a, b) => a))
  println(tuple((a: Int, b: String) => a + b.length))
  println(tuple((a: Any, b) => b.length))
  println(tuple(_ + _.length))
  println(tuple(plus))
  println(named((a, b) => a + b.length))
  println(both((a, b) => s"$a $b"))
  println(context((a, b) ?=> a + b.length))
  println(generic((a = 4, b = "x"))((a, b) => b * a))
  println(generic((4, "x"))(plus))
  println(upper((a: Int, b: String) => a))
  println(upper(plus))
  println(Members().m((a, b) => a + b.length))
  println(Members().m(plus))
