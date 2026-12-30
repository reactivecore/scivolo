trait Sh[A]:
  def s: String
trait Lo:
  given lo: [A] => Sh[A] = new Sh[A] { def s = "other" }
object Sh extends Lo:
  given Sh[Nil.type] = new { def s = "Nil" }
  given Sh[List[Nothing]] = new { def s = "List[Nothing]" }
  given Sh[None.type] = new { def s = "None" }
  given Sh[Option[Nothing]] = new { def s = "Option[Nothing]" }
  given Sh[String | Option[Nothing]] = new { def s = "String | Option[Nothing]" }
  given [A] => (a: Sh[A]) => Sh[List[Option[A]]] = new { def s = s"List[Option[${a.s}]]" }
  given Sh[Some[Int]] = new { def s = "Some[Int]" }

// The variables of a function argument's parameters, one below the other.
def pair[A, B >: A](x: A, y: B)(f: ((A, B)) => B)(using s: Sh[A]): String = s.s
def folded[A, B >: A](x: List[A], y: B)(f: ((A, B)) => B): B = x.foldLeft(y)((b, a) => f((a, b)))
def taking[A, B >: A](x: A, y: B)(f: (A => B) => B): B = f(a => a)
def declared[A, B >: List[A]](x: A, y: B)(f: A => B)(using s: Sh[A]): String = s.s
def whole[A, B >: A](x: List[A], y: B)(f: List[A] => B): B = f(x)
def same[A, B >: A](x: A, y: B)(f: B => B): B = f(y)
def sameOf[A, B >: A](x: List[A], y: B)(f: B => B)(using s: Sh[B]): String = s.s
def of[A](a: A)(using s: Sh[A]): String = s.s
def constructor[F[+_], A, B >: A](f: F[A])(g: F[B] => B): (F[B], B) = (f, g(f))

def step[A](a: A)(f: A => A): A = f(a)
def below[A, B <: List[A]](x: A, y: B)(f: (B, A) => B)(using a: Sh[A], b: Sh[B]): String = a.s + ", " + b.s

// The fresh variable of the first function stays open for the later ones.
def init[S, T >: S](s: S)(up: S => T)(fin: T => T): T = fin(up(s))
def init2[S, T >: S](s: S)(up: S => S)(fin: T => T): T = fin(up(s))
def three[A, B >: A, C >: B](a: A)(f: A => A)(g: B => B)(h: C => C): C = h(g(f(a)))

trait Lower:
  given [A] => Kind[A] = new Kind[A] { def k = "other" }
trait Kind[A]:
  def k: String
object Kind extends Lower:
  given any: Kind[Option[Any]] = new Kind[Option[Any]] { def k = "Option[Any]" }
  given nothing: Kind[Option[Nothing]] = new Kind[Option[Nothing]] { def k = "Option[Nothing]" }
def kind[A](a: A)(using k: Kind[A]): String = k.k

@main def improvedinstances(): Unit =
  println(pair(Some(1), "a")(p => p._2))
  println(folded(List(1, 2), "a")(p => p._1 * 2))
  println(taking(Left("a"), Right(1))(k => k(Right(3))))
  println(taking(None, Option(1))(k => k(Option(3))))
  println(declared(Nil, List(1))(a => List(a)))
  println(whole(List(List(List())), Vector())(p => p))
  println(same(None, None)(x => Option.empty))
  println(sameOf(List(None), None)(x => x))
  println(constructor(List(Nil))(xs => xs.flatten))
  println(constructor(List(Option.empty))(xs => Some(1)))
  println(List(None, None).fold(None)((a, b) => a.orElse(b)))
  println(List(Nil, Nil).fold(Nil)(_ ++ _))
  println(of(List("a").fold(None)((a, b) => a)))
  println(List("a").fold(None)((a, b) => Option.empty))
  // The bound of the fresh variable reaches the ones above it.
  println(of(step(Nil)(x => x.map(identity))))
  println(of(step(Nil)(x => x.flatMap(y => y))))
  val r = List(1, 2).foldLeft(None)((acc, x) => acc.flatMap(y => Some(y)))
  val q: Option[Int] = r
  println(q)
  println(below(None, List(None))((b, a) => b))
  // A parameter whose type is a variable bounds that variable.
  println(step(Nil)(x => x.foldRight(Nil)((a, b) => a :: b)))
  println(List(1).foldRight(Nil)((y, x) => x.foldRight(Nil)((a, b) => a :: b)))
  println(init(Nil)(x => x)(x => 1 :: x))
  println(init2(Nil)(x => x)(x => 1 :: x))
  println(init(None)(x => x)(x => Some(1)))
  val z = three(None)(x => x.zip(x).map(_._1))(x => Option(x).flatten)(x => x)
  println(kind(z))
