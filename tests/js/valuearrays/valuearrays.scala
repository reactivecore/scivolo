class Arr(val a: Array[Int]) extends AnyVal:
  def sum(from: Int, to: Int): Int = a.slice(from, to).sum
  def scaled(k: Int): Arr = new Arr(a.map(i => i * k))

object valuearrays:
  val first: Arr => Int = arr => arr.a(0)

  def main(args: Array[String]): Unit =
    val boxed: Any = new Arr(Array(1, 2, 3))
    val len: Arr => Int = arr => arr.a.length
    println(len(new Arr(Array(1, 2, 3))))
    println(boxed.asInstanceOf[Arr].a.mkString(","))
    println(first(new Arr(Array(7, 8))))
    val mk: Int => Arr = n => new Arr(Array.fill(n)(n))
    println(mk(3).a.toList)
    println(new Arr(Array(1, 2, 3, 4)).sum(1, 3))
    println(new Arr(Array(1, 2)).scaled(5).a.toList)
    val isNull: Arr => Boolean = arr => arr.a == null
    println(isNull(null.asInstanceOf[Arr]))
