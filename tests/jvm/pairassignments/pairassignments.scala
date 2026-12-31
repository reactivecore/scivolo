class Vec(val x: Int):
  def +(o: (Int, Int)): Vec = Vec(x + o._1)
  def +(o: List[Int]): Vec = Vec(x + o.size + 10)
  def +=(s: String): Unit = println(s)

class Num(val x: Int) { def +(o: (Int, Int)): Num = Num(x + o._1) }
extension (n: Num) def +=(s: String): Unit = println("extension " + s)

@main def pairassignments(): Unit =
  var v = Vec(1)
  v += 3 -> 4
  v += Nil
  println(v.x)
  v += "text"
  v += { val q = 3; q -> 4 }
  println(v.x)
  println(List(1, 2).map { i => var w = Vec(i); w += i -> i; w.x })
  val array = Array(Vec(1))
  array(0) += 5 -> 6
  println(array(0).x)
  var n = Num(1)
  n += 3 -> 4
  println(n.x)
