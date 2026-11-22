package selferasure

abstract class Tree

trait WithEndMarker:
  self: Tree =>
  final def dropEndMarker(): self.type = this
  def asThis: this.type = this
  def twice = dropEndMarker().dropEndMarker()

trait Typed[A]:
  self: Tree =>
  def elems(a: A): List[A] = List(a)
  def typed: this.type = this

class Def extends Tree with WithEndMarker with Typed[String]

object Main:
  def main(args: Array[String]): Unit =
    println(Def().dropEndMarker() != null)
    println(Def().twice.isInstanceOf[Def])
    println(Def().typed.elems("a"))
