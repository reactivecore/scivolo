object Functions {
  def size(xs: Int*): Int = xs.size
  def generic[T](xs: T*): Int = xs.size
  def named(name: String, xs: Int*): String = name + xs.sum

  def ofList[R](f: List[Int] => R): R = f(List(1, 2))
  def applied[A, B](a: A)(f: A => B): B = f(a)
  def single[T, R](f: Seq[T] => R, t: T): R = f(Seq(t))
  def pair[A, B](a: A, b: B)(f: (A, B) => String): String = f(a, b)
}

class Counted {
  var evaluated = 0
  def count(x: Int): Int = { evaluated += 1; x }
  def over(xs: => Int*): String = "repeated " + xs.sum + xs.size
  def over(x: String): String = "string " + x
  def after(name: String, xs: => Int*): String = name + " repeated " + xs.size
  def after(name: String, x: String): String = name + " string " + x
}

object repeatedfunctions {
  import Functions.*

  def main(args: Array[String]): Unit = {
    println((ofList(size), applied(Seq(1, 2))(size), single(size, 1), single(generic[String], "a")))
    println((Option(Seq(1, 2)).map(size), List(Seq(1), Nil).map(size), pair("a", List(1, 2))(named)))
    val c = new Counted
    println((c.over(c.count(1), 2), c.evaluated, c.over("a"), c.over(List(1, 2)*)))
    println((c.after("n", 1, 2), c.after("n", "x"), c.after("n"), c.after("n", List(1)*)))
  }
}
