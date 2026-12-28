class Cause[+E]
class Z[-R, +E, +A](val tag: String)
class Gen[T](val t: T)
case class Box[T](t: T)
object Applied { def apply[T](t: T, n: Int): String = s"$t$n" }
class Ops[A](val a: A) { def pair[B](b: B): (A, B) = (a, b) }
object Sized { def of(x: Int): Int = x; def of(x: Int, y: Int): Int = x + y }

def one[A](name: String)(f: A => Any): Unit = println(name)
def fail[E](c: Cause[E])(implicit t: DummyImplicit): Int = 1
def lazy1[A](name: String)(f: (=> A) => Any): Unit = println(name)
def not[R, E](v: => Z[R, E, Boolean]): Z[R, E, Boolean] = new Z("not " + v.tag)
def g[T](t: T): List[T] = List(t)
def bounded[T <: CharSequence](t: T): Int = t.length
def two[A, B](a: A, b: B): String = s"$a $b"
def swapped[A](n: Int, a: List[A]): Int = n + a.size
def many[A](as: A*): Int = as.size
def show[A](a: A)(using o: Ordering[A]): String = o.max(a, a).toString
def leading(using o: Ordering[Int])(a: Int): Int = o.max(a, 2)
def run1[A](a: A)(f: A => String): String = f(a)
def apply2[A, B, C](f: (A, B) => C)(a: A, b: B): C = f(a, b)

object calleeparams {
  def main(args: Array[String]): Unit = {
    one("fail")(fail(_))
    one("named")(c => fail(c))
    lazy1("not")(not(_))

    val f = g(_)
    println(f(1))
    val gen = Gen(_)
    println(gen(2).t)
    val box = Box(_)
    println(box(3))
    val b = bounded(_)
    println(b("abc"))
    val t = two(_, _)
    println(t(1, "x"))
    val u = two(_, 5)
    println(u(1))
    val s = (l, n) => swapped(n, l)
    println(s(List(1, 2), 3))
    val a = Applied(_, 7)
    println(a("a"))
    val p = new Ops(3).pair(_)
    println(p("q"))
    val m = many(_)
    println(m(List(1)))
    val o = Sized.of(_)
    println(o(3))
    val l = leading(_)
    println(l(1))

    println(run1(4)(show(_)))
    println(apply2(two(_, _))(1, 2))
    println(apply2((x, y) => two(y, x))(1, 2))
    println(List(1, 2).map(g(_)))
    val e: Either[String, Int] => Any = Left(_)
    println(e(Right(1)))
  }
}
