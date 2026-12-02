class Box(val v: Int):
  def map(f: Int => Int): Box = { println("map called"); Box(f(v)) }
  def flatMap(f: Int => Box): Box = f(v)

inline def same(b: Box): Box = for x <- b yield x

object inlinedformaps:
  def main(args: Array[String]): Unit =
    val r = for x <- Box(1) yield x
    println(r.v)
    val q = same(Box(2))
    println(q.v)
