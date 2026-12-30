import scala.compiletime.testing.typeCheckErrors

// Errors in the arguments of failed calls, which dotty lists as often as it types the arguments.
trait Sh[A]; class Plain; def sh[A](a: A)(using Sh[A]): Int = 1
class W {
  def h(g: Int => Int, i: Int): Int = i
  def h2(i: Int, g: Int => Int): Int = i
  def g(i: Int, j: Int): Int = i
  def f(g: Int => Int, k: Int => Int, i: Int): Int = i
  def o(x: Int): Int = x
  def o(g: Int => Int): Int = 1
  def p(x: Int, y: Int): Int = x
  def p(x: String, y: Int): Int = 1
  def q(x: Int => Int, y: Int): Int = 1
  def q(x: Int => Int, y: String): Int = 1
}
val w = new W

@main def Test = {
  println(typeCheckErrors("""w.h(x => sh(new Plain), 1.foo)""").map(_.column))
  println(typeCheckErrors("""w.h(x => x, sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.h(x => sh(new Plain), 1)""").map(_.column))
  println(typeCheckErrors("""w.h2(sh(new Plain), x => sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.f(x => sh(new Plain), y => sh(new Plain), sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.h(x => sh(new Plain), 'a')""").map(_.column))
  println(typeCheckErrors("""w.h(x => sh(new Plain), "s")""").map(_.column))
  println(typeCheckErrors("""w.h(x => 1.foo, sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.h(x => sh(new Plain), { val y: Int = 1.foo; y })""").map(_.column))
  println(typeCheckErrors("""w.h(x => sh(new Plain), w.g(sh(new Plain), 1))""").map(_.column))
  println(typeCheckErrors("""w.h((x: Int) => sh(new Plain), sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.g(sh(new Plain), sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.h(x => "s", sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.h(x => w.g(x, sh(new Plain)), sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.o(sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.o(1.foo)""").map(_.column))
  println(typeCheckErrors("""w.o("s")""").map(_.column))
  println(typeCheckErrors("""w.o(x => sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.o(x => 1.foo)""").map(_.column))
  println(typeCheckErrors("""w.p(sh(new Plain), 1)""").map(_.column))
  println(typeCheckErrors("""w.p({ val y: Int = 1.foo; y }, sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.p(1, 1.foo)""").map(_.column))
  println(typeCheckErrors("""w.p({ val y: Int = 1.foo; y }, "s")""").map(_.column))
  println(typeCheckErrors("""w.q(x => sh(new Plain), 1)""").map(_.column))
  println(typeCheckErrors("""w.q(x => x, sh(new Plain))""").map(_.column))
  println(typeCheckErrors("""w.q(x => 1.foo, 1)""").map(_.column))
  println(typeCheckErrors("""w.o(w.o(sh(new Plain)))""").map(_.column))
  println(typeCheckErrors("""w.o(w.o({ val y: Int = 1.foo; y }))""").map(_.column))
  println(typeCheckErrors("""w.o(w.g(sh(new Plain), 1))""").map(_.column))
  println(typeCheckErrors("""w.o((x: Int) => sh(new Plain))""").map(_.column))
}
