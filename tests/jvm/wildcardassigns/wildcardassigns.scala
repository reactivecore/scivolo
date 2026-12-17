class Buf[T](var xs: List[T]) { def mp[B](f: T => B, k: Int = 1): Buf[B] = new Buf(xs.map(f)) }

class Box[T](var v: T) {
  def any: Box[?] = new Box[Int](1)
  def local(): String = {
    var w = any.v
    w = any.v
    w.toString
  }
}

class Kept extends Box[String]("k") { var y = any.v }

object wildcardassigns {
  def any: Buf[?] = new Buf(List("w"))
  def main(args: Array[String]): Unit = {
    var w = any.mp(x => List(x), k = 2)
    w = any.mp(x => List(x), k = 3)
    println(w.xs)
    var p = any.mp(x => List(x), 2)
    val q = any.mp(x => Option(x), 3).mp(o => List(o), 4)
    p = any.mp(x => List(x), 5)
    println(p.xs)
    println(q.xs)
    var d = any.mp(x => List(x))
    d = any.mp(x => List(x, x))
    println(d.xs)
    println(new Box("b").local())
    val k = new Kept
    k.y = k.y
    println(k.y)
  }
}
