object A { def f(a: Int, xs: Int*): String = s"$a $xs"; def f(s: String): String = s }
object B { def f(a: Long): String = s"L$a"; def f(s: String): String = s }
object B2 { def f(a: Double): String = s"D$a"; def f(a: Long): String = s"L$a" }
object B3 { def f(a: Double): String = s"D$a"; def f(a: Any): String = s"Any$a" }
object C { def f(xs: Int*): String = s"I$xs"; @scala.annotation.targetName("g") def f(xs: String*): String = s"S$xs" }
object C2 { def f(a: Int): String = s"one$a"; def f(xs: Int*): String = s"many$xs" }
object D { def f(a: Int, b: Int = 2): String = s"$a $b"; def f(s: String): String = s }
object D2 { def f(a: Int, b: Int = p(2), c: Int*): String = s"$a $b $c"; def f(s: String): String = s }
object D3 { def f(a: Int, b: Int): String = s"dflt $a $b"; def f(a: Int, b: Int, c: Int = 3): String = s"three $a $b $c" }
object E { def f(a: => Int): String = { print("in "); s"$a $a" }; def f(s: String): String = s }
object E2 { def f(a: => Long): String = { print("in "); s"$a" }; def f(s: String): String = s }
object F { def f[T](a: T): String = s"T$a"; def f(a: String): String = s"String $a" }
object F2 { def f[T](a: T): String = s"T$a"; def f[T](a: List[T]): String = s"List $a" }
object F3 { def f[T](a: T, xs: T*): String = s"T$a $xs"; def f[T](a: List[T]): String = s"List $a" }
object G { def f(a: Int)(b: Int): String = s"$a $b"; def f(a: Int): String = s"$a" }
object G2 { def f(a: Int)(b: Int): String = s"$a $b"; def f(a: String)(b: Int): String = s"s$a $b" }
object G3 { def f(a: Int*)(b: Int): String = s"$a $b"; def f(a: String)(b: Int): String = s"s$a $b" }
object H { given s: String = "given"; def f(a: Int)(using s: String): String = s"$a $s"; def f(a: Any): String = s"any $a" }
object I { def f(g: Int => Int): String = s"fun ${g(1)}"; def f(s: String): String = s }
trait Fn { def go(i: Int): Int }
object I2 { def f(g: Fn): String = s"sam ${g.go(1)}"; def f(s: String): String = s }
object J { def f(a: Int): Int = a; def f(a: Any): String = s"any$a" }
object J2 { def f(a: Int, xs: Int*): Int = a; def f(a: Int, b: Any): String = s"any$b" }
class K { def f(a: Any): String = "K.any"; def f(a: Int): String = "K.int" }
class K2 extends K { override def f(a: Int): String = "K2.int"; def f(a: String, xs: Any*): String = s"K2 $a $xs" }
class M(val s: String) { def this(i: Int) = this(s"i$i"); def this(i: Int, xs: Int*) = this(s"$i $xs"); def this(l: Long, b: Boolean) = this(s"L$l $b") }
class N[T](val s: String) { def this(i: Int, xs: T*) = this(s"$i $xs") }
object O { def f(a: AnyRef): String = "ref"; def f(a: String): String = s"str $a" }
object R { def f(a: Int): String = s"int$a"; def f(a: String): String = a }
object S { def f(a: Short): String = s"short$a"; def f(a: Int): String = s"int$a"; def f(a: Long): String = s"long$a" }
object T { def f(a: Option[Int], xs: String*): String = s"$a $xs"; def f(a: List[Int], xs: String*): String = s"$a $xs" }
object U { def f(a: List[Int]): String = s"$a"; def f(s: String): Any = s }
object V { def f(a: Float, b: Double): String = s"$a $b"; def f(a: Double, b: Float): String = s"$a $b!"; def f(s: String): String = s }
object W { def f(xs: (Int, Int)*): String = s"$xs"; def f(s: String): String = s }
trait X[T] { def f(a: T, xs: T*): String = s"X$a $xs"; def f(a: T, b: Boolean): String = s"X2$a $b" }
object X1 extends X[Int]

def p(i: Int): Int = { print(s"$i "); i }
def s(i: String): String = { print(s"$i "); i }

@main def run(): Unit = {
  println(Mac.call(A, "f")(1, 2, 3))
  println(Mac.call(A, "f")(p(1), p(2), p(3)))
  println(Mac.call(A, "f")(1))
  println(Mac.call(A, "f")(s("s")))
  println(Mac.spread(A, "f", 1)(List(5, 6)*))
  println(Mac.spread(A, "f", p(1))(p(5), p(6)))
  println(Mac.spread(A, "f _ xs", p(1))(List(p(5), p(6))*))
  println(Mac.call(B, "f")(1))
  println(Mac.call(B2, "f")(1))
  println(Mac.call(B2, "f")(1.5f))
  println(Mac.call(B3, "f")(1.5f))
  println(Mac.call(B3, "f")(1))
  println(Mac.call(C, "f")(1, 2))
  println(Mac.call(C, "f")("a"))
  println(Mac.call(C2, "f")(1))
  println(Mac.call(C2, "f")(1, 2))
  println(Mac.call(C2, "f")())
  println(Mac.call(D, "f")(1))
  println(Mac.call(D, "f b a")(p(1), p(2)))
  println(Mac.call(D2, "f")(p(1)))
  println(Mac.call(D2, "f")(p(1), p(3), p(4), p(5)))
  println(Mac.call(D3, "f")(1, 2))
  println(Mac.call(E, "f")(p(1)))
  println(Mac.call(E2, "f")(1))
  println(Mac.call(F, "f")("s"))
  println(Mac.callT[Int](F, "f")(1))
  println(Mac.callT[String](F, "f")("s"))
  println(Mac.callT[Int](F2, "f")(List(1)))
  println(Mac.callT[Int](F2, "f")(1))
  println(Mac.callT[Int](F3, "f")(1, 2, 3))
  println(Mac.call(G, "f")(1))
  println(Mac.curried(G2, "f", 7)(1))
  println(Mac.curried(G2, "f", 7)("x"))
  println(Mac.curried(G3, "f", 7)(1, 2))
  println(Mac.call(H, "f")(1))
  println(Mac.call(I, "f")((x: Int) => x + 1))
  println(Mac.call(I2, "f")((x: Int) => x + 2))
  println(Mac.call(J, "f")(1))
  println(Mac.callR[String](J, "f")(1))
  println(Mac.callR[Int](J, "f")(1))
  println(Mac.callR[Any](J, "f")(1))
  println(Mac.callR[Int](J2, "f")(1, 2))
  println(Mac.callR[String](J2, "f")(1, 2))
  println(Mac.call(new K2, "f")(1))
  println(Mac.call(new K2, "f")("a"))
  println(Mac.call(new K2, "f")("a", 1, 'c'))
  println(Mac.make[M](1).asInstanceOf[M].s)
  println(Mac.make[M]("a").asInstanceOf[M].s)
  println(Mac.make[M](1, 2, 3).asInstanceOf[M].s)
  println(Mac.make[M](1, true).asInstanceOf[M].s)
  println(Mac.call(O, "f")(null))
  println(Mac.call(R, "f")('a'))
  println(Mac.call(S, "f")('a'))
  println(Mac.call(T, "f")(Some(1), "x", "y"))
  println(Mac.call(T, "f")(Nil))
  println(Mac.call(U, "f")(Nil))
  println(Mac.call(V, "f")(1.0f, 1.0))
  println(Mac.call(W, "f")((1, 2), (3, 4)))
  println(Mac.call(X1, "f")(1, 2))
  println(Mac.call(X1, "f")(1, true))
  println(Mac.call("abcabc", "indexOf")("c"))
  println(Mac.call("abcabc", "indexOf")("c", 3))
  println(Mac.call("abcabc", "indexOf")('c'))
  println(Mac.call(new StringBuilder("x"), "append")(1))
  println(Mac.call(new java.lang.StringBuilder("x"), "append")('c'))
  println(Mac.call(new java.lang.StringBuilder("x"), "append")("c"))
  println(Mac.call(1, "+")(2L))
  println(Mac.call(1, "+")("a"))
  println(Mac.call(3, "==")(3))
  println(Mac.show(A, "f")(1, 2, 3))
  println(Mac.show(B, "f")(1))
  println(Mac.show(D, "f")(1))
  println(Mac.show(D2, "f")(1))
  println(Mac.show(E2, "f")(1))
  println(Mac.show(I2, "f")((x: Int) => x + 2))}
