import scala.scalanative.runtime.struct

@struct class Pair(val a: Int, val b: Long)

def make(a: Int): Pair = new Pair(a, a * 2L)

def swap(p: Pair): Pair = new Pair(p.b.toInt, p.a.toLong)

@main def structvalue(): Unit =
  val p = make(3)
  println(p.a + p.b)
  val q = swap(p)
  println(q.a)
