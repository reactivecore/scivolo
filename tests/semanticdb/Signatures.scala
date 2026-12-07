package sdb7.sigs

trait Config
trait Functor[F[X]]
type Configured[T] = Config ?=> T
type Pair[A] = (A, A)
type Elem[X] = X match { case List[t] => t }
type Upper[T] <: Iterable[T]
implicit class Rich(val i: Int):
  def twice: Int = i * 2

abstract class Base:
  type T
  def poly[A, B <: A](a: A)(using b: B): List[A]
  def wild: List[? <: AnyRef]
  def hk[K[_]](k: K[Int]): K[Int]
  val rec: { def size: Int; type U = Int }
  type Lam = [Z] =>> Map[Z, Z]
  def bounded[S <: AnyRef { def size: Int }](s: S): S

class Gen[T](val t: T):
  def map[U](f: T => U): Gen[U] = Gen(f(t))

class Setters(val p: Int, var q: Int):
  def p_=(x: Int): Unit = ()
  def q_=(x: String): Unit = ()
  val a = 1
