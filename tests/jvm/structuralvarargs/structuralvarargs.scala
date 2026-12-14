import scala.reflect.Selectable.reflectiveSelectable

class V:
  def vb(xs: Int*): Any = xs.sum.toString
  def lazily(x: => Int): Any = x + x
  def both(a: String, b: => Int, xs: String*): Any = a * b + xs.mkString

class Log extends Selectable:
  def selectDynamic(name: String): Any = name
  def applyDynamic(name: String)(args: Any*): Any = s"$name/${args.length}:${args.mkString(",")}"

class FirstApart extends Selectable:
  def selectDynamic(name: String): Any = name
  def applyDynamic(name: String)(first: Int, others: Any*): Any = s"$name/$first/${others.mkString(",")}"

class Hidden { private def h: Any = 1; def use = h }
class Shown extends Hidden { def h(x: Int): Int = x + 1 }

object StructuralVarargs:
  var evaluated = 0
  def next(): Int = { evaluated += 1; evaluated }

  def repeated(v: V { def vb(xs: Int*): String }): String = v.vb(1, 2)
  def spread(v: V { def vb(xs: Int*): String }, s: Seq[Int]): String = v.vb(s*)
  def byName(v: V { def lazily(x: => Int): Int }): Int = v.lazily(next())
  def mixed(v: V { def both(a: String, b: => Int, xs: String*): String }): String = v.both("a", 2, "b", "c")

  def newByName(l: Log { def add(x: => Int, y: Int): String }): String = l.add(next(), 5)

  def main(args: Array[String]): Unit =
    val v = new V:
      override def vb(xs: Int*): String = "s" + xs.sum
      override def lazily(x: => Int): Int = x + x
      override def both(a: String, b: => Int, xs: String*): String = a * b + xs.length
    println(repeated(v))
    println(spread(v, List(3, 4)))
    println(byName(v))
    println(mixed(v))
    println(evaluated)
    println(newByName(new Log().asInstanceOf[Log { def add(x: => Int, y: Int): String }]))
    println(evaluated)
    val apart = new FirstApart().asInstanceOf[FirstApart { def all(x: Int, ys: String*): String }]
    println(apart.all(1, "a", "b"))
    val shown: Hidden { def h(x: Int): Int } = new Shown
    println(shown.h(4))
