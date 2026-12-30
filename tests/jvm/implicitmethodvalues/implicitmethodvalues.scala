trait Ctx { def n: Int }
case class C(n: Int) extends Ctx

def mi(implicit a: Int): Int = a + 1
def mp[A](implicit a: A): A = a
def two(implicit a: Int, b: String): String = b * a
def after(k: Int)(implicit a: Int): Int = k * a
def run(f: Ctx => Int): Int = f(C(5))
def viaCtx(implicit c: Ctx): Int = c.n
def gives(implicit a: Int): Int => Int = _ + a

@main def implicitmethodvalues(): Unit =
  val f: Int => Int = mi
  println(f(3))
  val g: (Int, String) => String = two
  println(g(2, "ab"))
  val h: Int => Int = after(4)
  println(h(3))
  val p: Int => Int = mp
  println(p(7))
  println(run(viaCtx))
  println(List(1, 2).map(mi))
  // The function type bounds a type variable.
  val o: Option[Int => Int] = Some(mi)
  println(o.get(1))
  val t: (Int => Int, Int) = (mi, 1)
  println(t._1(2))
  val l: List[Int => Int] = List(mi, after(2))
  println(l.map(_(3)))
  implicit val i: Int = 10
  val k: Int => Int = gives
  println(k(1))
