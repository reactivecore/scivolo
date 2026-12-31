import Result.*
import Maybe.*
import Tree.*

opaque type Result[+E, +A] = Success[A] | Failure[E]

object Result:
  opaque type Success[+A] = A
  final class Failure[+E](val error: E)

  def success[A](a: A): Result[Nothing, A] = a
  def failure[E](e: E): Result[E, Nothing] = new Failure(e)

  extension [E, A](self: Result[E, A])
    def show: String =
      if self.isInstanceOf[Failure[?]] then s"failure ${self.asInstanceOf[Failure[E]].error}"
      else s"success $self"

opaque type Maybe[+A] >: (Absent | Present[A]) = Absent | Present[A]

object Maybe:
  sealed abstract class Absent
  case object Absent extends Absent
  opaque type Present[+A] = A

  def present[A](a: A): Present[A] = a

  extension [A](self: Maybe[A])
    def orElse[B >: A](b: B): B = self match
      case _: Absent => b
      case a => a.asInstanceOf[A]

type Tree = Leaf | Node

object Tree:
  final case class Leaf(value: Int)
  final case class Node(left: Tree, right: Tree)

  def sum(t: Tree): Int = t match
    case Leaf(v) => v
    case Node(l, r) => sum(l) + sum(r)

object companionwildcards:
  def main(args: Array[String]): Unit =
    println(success(3).show)
    println(failure("no").show)
    val some: Maybe[Int] = present(4)
    val none: Maybe[Int] = Maybe.Absent
    println((some.orElse(0), none.orElse(0)))
    println(sum(Node(Leaf(1), Node(Leaf(2), Leaf(3)))))
