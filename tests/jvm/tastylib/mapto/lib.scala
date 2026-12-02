package maptolib

import scala.deriving.Mirror

trait Mapping[A, B]:
  def to(a: A): B

object Mapping:
  def from[A, B](f: A => B): Mapping[A, B] = new Mapping[A, B] { def to(a: A) = f(a) }

trait Macros[T] { this: Transput[T] =>
  inline def mapTo[C <: Product](using mc: Mirror.ProductOf[C]): ThisType[C] =
    this.map(Mapping.from((t: T) => mc.fromProduct(Tuple1(t))))
}

trait Transput[T] extends Macros[T]:
  type ThisType[X] <: Transput[X]
  def map[U](m: Mapping[T, U]): ThisType[U]
  def show: String

case class Query[T](name: String) extends Transput[T]:
  type ThisType[X] = Query[X]
  def map[U](m: Mapping[T, U]): Query[U] = Query(name)
  def show = "?" + name

def query[T](name: String): Transput[T] = Query[T](name)
