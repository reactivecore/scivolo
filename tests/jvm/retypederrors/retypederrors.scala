import scala.compiletime.testing.typeCheckErrors

// Errors inside the arguments of failed calls: dotty types an argument again only if the error is the
// argument's own.
class W {
  def i(a: Int): Int = 1
  def f(a: Int => Int): Int = 1
  def g(a: Int => Int, b: Int): Int = 1
  def h(a: Int, b: String): Int = 1
  def b(a: => Int): Int = 1
  def l(a: List[Int]): Int = 1
  def t[T](a: T, b: T): T = a
  def d(a: Int, b: Int = 2): Int = 1
}
val w = new W

@main def Test = {
  println(typeCheckErrors("""w.g(x => w.f(1), w.i("s"))""").map(_.column))
  println(typeCheckErrors("""List(1 -> zz)""").map(_.column))
  println(typeCheckErrors("""w.i(1 max zz)""").map(_.column))
  println(typeCheckErrors("""w.i(1 + zz)""").map(_.column))
  println(typeCheckErrors("""w.i(w.i(1) + zz)""").map(_.column))
  println(typeCheckErrors("""val s: String = 1 + zz""").map(_.column))
  println(typeCheckErrors("""w.i(zz.foo)""").map(_.column))
  println(typeCheckErrors("""w.i({ def q: Int = zz; q })""").map(_.column))
  println(typeCheckErrors("""w.i(try zz catch { case _ => 1 })""").map(_.column))
  println(typeCheckErrors("""w.i(if zz then 1 else 2)""").map(_.column))
  println(typeCheckErrors("""w.i(if true then "s" else 2)""").map(_.column))
  println(typeCheckErrors("""w.i(if true then "s" else zz)""").map(_.column))
  println(typeCheckErrors("""w.i(true match { case true => "s"; case false => 1 })""").map(_.column))
  println(typeCheckErrors("""w.i(true match { case true => 1; case false => zz })""").map(_.column))
  println(typeCheckErrors("""w.f(x => zz)""").map(_.column))
  println(typeCheckErrors("""w.f(x => x + zz)""").map(_.column))
  println(typeCheckErrors("""w.f(x => { zz; x })""").map(_.column))
  println(typeCheckErrors("""w.f((x: Int) => x + zz)""").map(_.column))
  println(typeCheckErrors("""w.f(_.foo.bar)""").map(_.column))
  println(typeCheckErrors("""w.h("s", zz)""").map(_.column))
  println(typeCheckErrors("""w.h("s", 1)""").map(_.column))
  println(typeCheckErrors("""w.h(a = zz, b = yy)""").map(_.column))
  println(typeCheckErrors("""w.b({ zz; 1 })""").map(_.column))
  println(typeCheckErrors("""w.l(List(zz))""").map(_.column))
  println(typeCheckErrors("""w.l(List(1, "s"))""").map(_.column))
  println(typeCheckErrors("""w.l(List(1).map(x => zz))""").map(_.column))
  println(typeCheckErrors("""w.t(1, zz)""").map(_.column))
  println(typeCheckErrors("""w.i(1)(zz)""").map(_.column))
  println(typeCheckErrors("""w.i(w.i(w.i("s"))(zz))""").map(_.column))
  println(typeCheckErrors("""w.i(w.t(w.i("s"), 1))""").map(_.column))
  println(typeCheckErrors("""w.i((1, zz))""").map(_.column))
  println(typeCheckErrors("""w.i(1.asInstanceOf[ZZ])""").map(_.column))
}
