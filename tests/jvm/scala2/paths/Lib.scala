package object paths {
  val cases = Cases
  type CaseOf[P] = cases.Case[P]
}

package paths {

  trait CasesDefs {
    class Case[P](val value: P)
    type IntCase = Case[Int]
    object Case {
      def apply[P](value: P): Case[P] = new Case(value)
    }
  }

  object Cases extends CasesDefs

  trait Cell {
    type T
    def get: T
    def show(x: T): String
  }

  object Cell {
    def apply[A](a: A): Cell = new Cell {
      type T = A
      def get: A = a
      def show(x: A): String = "cell " + x
    }
  }

  class Pair(val left: Cell, val right: Cell) {
    def first: left.T = left.get
    def second: right.T = right.get
    def showFirst(x: left.T): String = left.show(x)
  }

  object Fixed {
    val ints: Cell { type T = Int } = new Cell {
      type T = Int
      def get: Int = 41
      def show(x: Int): String = "int " + x
    }
    val cell: Cell = Cell("fixed")
    def int: ints.T = ints.get
    def make: cell.T = cell.get
    def take(x: cell.T): String = cell.show(x)
  }

  trait Linked[X]

  class Node(val hub: Hub) extends Linked[Hub] {
    def count: hub.Count = 3
    def counts: hub.Counts = Array(4)
    def add(g: hub.Step): Int = g(5)
  }

  /** Read before `Node`, which its parent refers to, has read `Hub`'s aliases. */
  class Hub extends Linked[Node] {
    type Count = Int
    type Counts = Array[Int]
    type Step = Int => Int
    def node: Node = new Node(this)
  }

  object Lib {
    implicit def intCase(i: Int): cases.Case[Int] = new cases.Case(i)
    def viaAlias(c: cases.IntCase): Int = c.value
    def viaPackage(c: CaseOf[String]): String = c.value
    def two(p: Pair)(x: p.left.T): String = p.left.show(x)
  }
}
