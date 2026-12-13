class C(implicit val i: Int, val s: String)

class D extends C(using 1, "d")
class E(implicit i: Int) extends C(using i, "e")
object O extends C(using 3, "o")

trait Tr(implicit val t: Int)
class U extends Tr(using 7)

class G[A](implicit val o: Ordering[A], val x: List[A])

class X()(implicit val i: Int)

enum En(implicit val i: Int):
  case A extends En(using 1)
  case B(x: Int) extends En(using x)

@main def implicitctorusing =
  val c = new C(using 1, "x")
  println((c.i, c.s))
  println(C(using 1, "z").s)
  println((new C()(using 2, "y")).s)
  println((new D().s, new E(using 4).i, O.s, new U().t))
  println(new C(using 5, "a") {}.i)
  println(new G[Int](using Ordering.Int, List(1)).x)
  println(new G(using Ordering.Int, List(2)).x)
  println(new X(using 3).i)
  println((En.A.i, En.B(4).i))

  implicit val k: Int = 9
  implicit val t: String = "t"
  println((new C).i)
  println(new C(using s = "n").i)
  println(new C(using i = 3).s)
