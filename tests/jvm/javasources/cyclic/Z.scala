package cyclic

import cyclicj.Sub

object Z {
  final class Receive(val n: Int)
  abstract class Base(val n: Int) { def twice: Int = n * 2 }
  trait Mark { def mark: String = "mark" }
  trait T { def foo: Int = 1; def node: Node[T] = new Node[T](this) }
  class Node[+X](val x: X) { def next = 2 }
  trait Bound { def id: Int }
  final class Known(val id: Int) extends Bound
  class Item[X](val t: X)
  abstract class F[X <: F[X]] { def self: X; def foo = 3 }

  val made: Sub = new Sub(4)
  val self = Sub.same(new Sub.Rec()).self
}

class Mid extends Inner with Extra
class Inner { class In(val n: Int) }
trait Extra { class Ex(val k: Int) }
