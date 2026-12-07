package sdb5

package object props:
  type Id = Int
  val constant = 2

package props:
  enum Tree[+A]:
    case Leaf
    case Node(left: Tree[A], value: A, right: Tree[A])

  trait Show[A]:
    def show(a: A): String
    extension (a: A) def shown: String = show(a)

  object Shows:
    given intShow: Show[Int] with
      def show(a: Int): String = a.toString
    given Show[String] = s => s
    given listShow[A](using s: Show[A]): Show[List[A]] with
      def show(as: List[A]): String = as.map(s.show).mkString
    implicit def conv(i: Int): String = i.toString
    inline given Long = 3L
    export intShow.show

  case class Point(x: Int, y: Int = 3)(val z: Int = 4)
  case object Origin

  class Params(private[this] val a: Int, protected[this] val b: Int, private[props] var c: Int)(using val ctx: String):
    def sum: Int = a + b + c

  trait A:
    def f: Int
    def g: Int = 1
    type T
    var counter: Int = 0

  trait C extends A:
    abstract override def g: Int = super.g + 1

  class D extends A with C:
    def f: Int = 3
    override def g: Int = 5
    type T = Int
    override def equals(o: Any): Boolean = false

  class Strings extends java.util.AbstractList[String] with Runnable:
    def get(i: Int): String = ""
    def size(): Int = 0
    def run(): Unit = ()
