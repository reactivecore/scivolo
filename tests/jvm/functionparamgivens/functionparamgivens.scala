/** Searches whose type has a type member of an argument that the call has not settled yet, as the
  * parameter type of a function: which given they find.
  */
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo {
  given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" }
  given list: [T] => (e: N[T]) => N[List[T]] = new N[List[T]] { def n = "List " + e.n }
  given opt: N[Option[Boolean]] = new N[Option[Boolean]] { def n = "Option" }
}
trait C[-T] { def n: String }
trait LoC { given low: C[Any] = new C[Any] { def n = "low" } }
object C extends LoC { given bool: C[Boolean] = new C[Boolean] { def n = "Boolean" } }
trait P[+T] { def n: String }
trait LoP { given low: P[Nothing] = new P[Nothing] { def n = "low" } }
object P extends LoP { given bool: P[Boolean] = new P[Boolean] { def n = "Boolean" } }
trait N2[A, B] { def n: String }
trait Lo2 { given low: [A, B] => N2[A, B] = new N2[A, B] { def n = "low" } }
object N2 extends Lo2 {
  given bools: N2[Boolean, Boolean] = new N2[Boolean, Boolean] { def n = "Booleans" }
  given same: [A] => N2[A, Int] = new N2[A, Int] { def n = "Int" }
}
trait NB[T] { def n: String }
trait LoB { given low: [T] => NB[T] = new NB[T] { def n = "low" } }
object NB extends LoB { given above: [T >: Int] => NB[T] = new NB[T] { def n = "above Int" } }
trait NU[T] { def n: String }
trait LoU { given low: [T] => NU[T] = new NU[T] { def n = "low" } }
object NU extends LoU { given below: [T <: Number] => NU[T] = new NU[T] { def n = "below Number" } }

class S { type St }
type W[T] = S { type St = T }
class SB extends S { type St = Boolean }
def of[T](t: T): W[T] = new S { type St = T }
def ofR[T](t: T): S { type St = T } = new S { type St = T }

def fq(s: S): (s.St => Int) = _ => 1
def fl(s: S): (List[s.St] => Int) = _ => 1
def fo(s: S): (Option[s.St] => Int) = _ => 1
def fb(s: S): (s.St => s.St) = x => x
def f2(s: S, t: S): ((s.St, t.St) => Int) = (_, _) => 1
def fw(s: S): W[s.St] = new S { type St = s.St }
def ff(s: S): ((s.St => Int) => Int) = _ => 1

def gf[A, B](f: A => B)(using n: N[A]): String = n.n
def gc[A, B](f: A => B)(using n: C[A]): String = n.n
def gp[A, B](f: A => B)(using n: P[A]): String = n.n
def gl[A, B](f: List[A] => B)(using n: N[A]): String = n.n
def g2[A, B, D](f: (A, B) => D)(using n: N2[A, B]): String = n.n
def g3[A, B](f: A => B)(using n: N2[A, B]): String = n.n
def gg[A, B](f: (A => B) => Int)(using n: N[A]): String = n.n
def two[A, B](f: A => B, g: A => B)(using n: N[A]): String = n.n
def same[A, B](f: A => B, a: A)(using n: N[A]): String = n.n
def gb[A, B](f: A => B)(using n: NB[A]): String = n.n
def gu[A, B](f: A => B)(using n: NU[A]): String = n.n
def ord[A, B](f: A => B)(using o: Ordering[A]): String = o.getClass.getName

@main def functionparamgivens(): Unit = {
  println("1 " + gf(fq(of(true))))
  println("2 " + gf(fq(ofR(true))))
  println("3 " + gf(fq(SB())))
  println("4 " + gf(fq(of[Boolean](true))))
  println("5 " + gf(fl(of(true))))
  println("6 " + gf(fo(of(true))))
  println("7 " + gl(fl(of(true))))
  println("9 " + gf(fb(of(true))))
  println("11 " + g2(f2(of(true), of(true))))
  println("12 " + g2(f2(of(true), of(1))))
  println("13 " + g3(fq(of(true))))
  println("14 " + g3(fb(of(true))))
  println("15 " + gf(fq(fw(of(true)))))
  println("16 " + gg(ff(of(true))))
  println("17 " + gc(fq(of(true))))
  println("18 " + gp(fq(of(true))))
  println("19 " + two(fq(of(true)), fq(of(false))))
  println("20 " + same(fq(ofR(true)), null.asInstanceOf[Boolean]))
  println("22 " + ord(fq(of(true))))
  println("24 " + gf(fq(of(1))))
  println("25 " + gf(fq(of("a"))))
  println("26 " + gf(fq(of(List(true)))))
  println("27 " + List(of(true)).map(x => gf(fq(x))))
  val s = of(true)
  println("28 " + gf(fq(s)) + gf(fl(s)))
  def loc[T](t: T) = gf(fq(of(t)))
  println("29 " + loc(true))
  println("31 " + gf((x: Boolean) => 1))
  println("32 " + gf(if s == null then fq(of(true)) else fq(of(true))))
  println("33 " + gb(fq(of(1))) + ", " + gb(fq(of(1: Int | Boolean))) + ", " + gb(fq(of[Any](1))) + ", " + gb(fq(of("a"))))
  println("34 " + gu(fq(of[Any](1))) + ", " + gu(fq(of(new { def a = 1 }))) + ", " + gu(fq(of(Integer.valueOf(1)))))
}
