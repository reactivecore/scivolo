package p

import scala.deriving.Mirror

trait Mapping[A, B]
object Mapping:
  def from[A, B](f: A => B)(g: B => A): Mapping[A, B] = new Mapping[A, B] {}

trait Macros[T] { this: Transput[T] =>
  inline def mapTo[C <: Product](using mc: Mirror.ProductOf[C]): ThisType[C] =
    this.map(Mapping.from((t: T) => mc.fromProduct(Tuple1(t)))(c => ???))
}

trait Transput[T] extends Macros[T]:
  private[p] type ThisType[X] <: Transput[X]
  def map[U](m: Mapping[T, U]): ThisType[U]
  def show: String

trait Input[T] extends Transput[T]:
  private[p] type ThisType[X] <: Input[X]
  def required: Boolean = true

case class Q[T](name: String) extends Input[T]:
  private[p] type ThisType[X] = Q[X]
  def map[U](m: Mapping[T, U]): Q[U] = Q(name)
  def show = "?" + name

def query[T](name: String): Input[T] = Q[T](name)

case class Req(a: Int)

@main def selftypeinline =
  val in = query[Int]("a").mapTo[Req]
  println(in.show)
  println(in.required)
