trait Ctx { type R; def r: R }
class Impl[A](val r: A) extends Ctx { type R = A }

class Box[A](val name: String)
given Box[String] = Box("string")
given Box[Int] = Box("int")

/** Methods whose results refer to their `using` parameter. */
object Lib {
  def id(using c: Ctx)(x: c.R): c.R = x
  def list(using c: Ctx)(x: c.R): List[c.R] = List(x)
  def fun(using c: Ctx)(f: c.R => Int): (c.R, Int) = (c.r, f(c.r))
  def own(using c: Ctx)(x: Ctx): (c.R, x.R) = (c.r, x.r)
  def gen[T](using c: Ctx)(x: T): Either[T, c.R] = Right(c.r)
  def named[T](using c: Ctx, b: Box[T])(): Either[T, c.R] = { println(b.name); Right(c.r) }
  def curried[T](using c: Ctx)(using b: Box[T])(): (T => Unit, c.R) = { println(b.name); ((t: T) => (), c.r) }
}

/** Methods whose parameter types leave type variables open. */
object Open {
  def right[A](x: Either[String, A]): A = x.toOption.get
  def second[A](x: (String => Unit, A)): A = x._2
}

def ids(using c: Ctx)(xs: List[c.R]): List[c.R] = xs.map(x => Lib.id(x))

@main def dependentusing(): Unit = {
  given ctx: Impl[String] = Impl("s")
  val a = List("a", "b").map(x => Lib.id(x))
  val as: List[String] = a
  val b = List("a", "b").flatMap(x => Lib.list(x))
  val bs: List[ctx.R] = b
  val c = List(1, 2).map(n => Lib.fun(s => s.length + n))
  val cs: List[(String, Int)] = c
  val other = Impl(5)
  val d = List(1, 2).map(n => Lib.own(other))
  val ds: List[(String, Int)] = d
  val e = Option(1).map(n => Lib.gen(n))
  val es: Option[Either[Int, String]] = e
  val f = if as.isEmpty then Lib.id("x") else Lib.id("y")
  val fs: ctx.R = f
  println((as, bs, cs, ds, es, fs, ids(List("p"))))

  val named: Either[String, Any] = Lib.named()
  println(named)

  val right = Open.right(Lib.named())
  val rights: String = right
  println(rights)
  val second = Open.second(Lib.curried())
  val seconds: ctx.R = second
  println(seconds)
  println(List(1).map(n => Open.right(Lib.named())))
  val same: Either[String, ctx.R] = Lib.named()
  println(same)

  println(shown(1, "a", List(2).head))
}
