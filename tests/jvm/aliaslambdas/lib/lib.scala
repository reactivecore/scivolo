package lib
import scala.reflect.ClassTag
class Bx[A, B](val a: A, val b: B) { def size = 1 }
type Al[A, B] = Bx[A, B]
type Al2[A, B] = Al[A, B]
type Fl[A, B] = Bx[B, A]
type One[A] = Bx[A, Int]
type L[+A] = List[A]
type Fn[A, B] = A => B
class Dsl[U[_]](v: Any) { def on: U[Int] = v.asInstanceOf[U[Int]]; def two: (U[Int], U[String]) = (on, v.asInstanceOf[U[String]]) }
class D1[K](k: K) extends Dsl[[X] =>> Al[K, X]](Bx(k, 5))
class D2[K](k: K) extends Dsl[[X] =>> Al2[K, X]](Bx(k, 5))
class D4[K](k: K) extends Dsl[[X] =>> L[(K, X)]](List((k, 5)))
class D5[K](k: K) extends Dsl[[X] =>> Fn[X, K]]((x: Int) => k)
class D6[K](k: K) extends Dsl[[X] =>> Map[K, X]](Map(k -> 5))
class D7[K <: String](k: K) extends Dsl[[X] =>> Al[K, X]](Bx(k, 5))
class D8[K](k: K) extends Dsl[[X] =>> Al[Al[K, X], X]](Bx(Bx(k, 5), 5))
class D9[K, G](k: K) extends Dsl[[X] =>> D9[K, X]](null) { def build = 3 }
def tag[T](t: T)(using c: ClassTag[T]): String = c.toString
trait Pick[T] { def n: String }
trait LowPick { given any: [T] => Pick[T] = new Pick[T] { def n = "any" } }
object Pick extends LowPick { given bx: [A] => Pick[Bx[A, Int]] = new Pick[Bx[A, Int]] { def n = "bx" } }
def pick[T](t: T)(using p: Pick[T]): String = p.n
