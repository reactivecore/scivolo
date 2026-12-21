import scala.language.implicitConversions

trait Functor[F[_]]
trait Applicative[F[_]] extends Functor[F]
trait FlatMap[F[_]] extends Functor[F]
trait Traverse[F[_]] extends Functor[F]

trait TraverseOps[F[_], A]:
  type TypeClassType <: Traverse[F]
  def traverse[G[_], B](f: A => G[B])(implicit G: Applicative[G]): String = s"traverse with $G"

trait FunctorOps[F[_], A]:
  type TypeClassType <: Functor[F]
  def map[B](f: A => B): String = "map"

type Named = AnyRef { def name: String }

object syntax:
  implicit def toFunctorOps[F[_], A](fa: F[A])(implicit F: Functor[F]): FunctorOps[F, A] { type TypeClassType = Functor[F] } =
    new FunctorOps[F, A] { type TypeClassType = Functor[F] }
  implicit def toTraverseOps[F[_], A](fa: F[A])(implicit F: Traverse[F]): TraverseOps[F, A] { type TypeClassType = Traverse[F] } =
    new TraverseOps[F, A] { type TypeClassType = Traverse[F] }
  implicit def toNamed[F[_], A](fa: F[A])(implicit F: Traverse[F]): Named =
    new { def name: String = s"named by $F" }

import syntax._
import scala.reflect.Selectable.reflectiveSelectable

object Refinedviews:
  def traversed[F[_]: Traverse: FlatMap, G[_]: Applicative, A, B](fa: F[A], f: A => G[B]): String =
    fa.traverse(f)

  def named[F[_]: Traverse: FlatMap, A](fa: F[A]): String = fa.name

  def main(args: Array[String]): Unit =
    implicit val t: Traverse[List] = new Traverse[List] { override def toString = "Traverse[List]" }
    implicit val m: FlatMap[List] = new FlatMap[List] {}
    implicit val a: Applicative[Option] = new Applicative[Option] { override def toString = "Applicative[Option]" }
    println(traversed[List, Option, Int, Int](List(1), Some(_)))
    println(named(List(1)))
