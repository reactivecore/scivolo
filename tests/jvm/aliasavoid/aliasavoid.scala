class Cell[A](var a: A)

object Test {
  type Lam[X] = Cell[List[X]]
  type Two[X, Y] = Map[X, Cell[Y]]
  type Fun[X] = X => List[X]
  type Id[X] = X

  trait Holder {
    type H
    type B <: String
    def lam: Lam[H]
    def two: Two[H, B]
    def fun: Fun[H]
    def low: Lam[B]
    def id: Id[B]
  }
  class Impl extends Holder {
    type H = Int
    type B = String
    def lam = Cell(List(3))
    def two = Map(1 -> Cell("b"))
    def fun = x => List(x)
    def low = Cell(List("s"))
    def id = "id"
  }

  def main(args: Array[String]): Unit = {
    val a = { val x: Holder = new Impl; x.lam }
    val b = { val x: Holder = new Impl; x.two }
    val c = { val x: Holder = new Impl; x.fun }
    val d = { val x: Holder = new Impl; x.low }
    val e = { val x: Holder = new Impl; x.id }
    val f = { val x: Holder = new Impl; List(x.lam) }
    println((a.a.size, b.size, d.a.head.length, e.length, f.head.a.head))
  }
}
