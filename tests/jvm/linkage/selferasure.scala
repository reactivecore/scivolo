package selferasure

abstract class Tree
class Leaf extends Tree

trait WithEndMarker:
  self: Tree =>
  final def dropEndMarker(): self.type = this
  def asThis: this.type = this
  def twice = dropEndMarker().dropEndMarker()
  def castThis(t: Tree): this.type = t.asInstanceOf[this.type]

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
    val tree: Tree & WithEndMarker = Def()
    println(tree.castThis(Leaf()).isInstanceOf[Leaf])
