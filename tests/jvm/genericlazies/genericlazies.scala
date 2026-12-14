// Local lazy values of generic value classes: of references, value classes, primitives, `Unit` and
// arrays, captured by functions and local classes, and initialized by branches.

class Name(val s: String) extends AnyVal
class Box[T](val x: T) extends AnyVal
class Arr[T](val xs: Array[T]) extends AnyVal
class Meters(val value: Double) extends AnyVal
class Opt[+A](val get: A) extends AnyVal:
  def isEmpty: Boolean = get == null
  def map[B](f: A => B): Opt[B] = new Opt(f(get))

object Genericlazies:
  def log[T](what: String, t: T): T =
    println(s"init $what")
    t

  def generic[T](t: T): T =
    lazy val local: Box[T] = new Box(log("generic", t))
    local.x
    local.x

  def branches(n: Int): String =
    lazy val local: Box[String] =
      if n == 0 then new Box("zero")
      else
        n match
          case 1 => new Box("one")
          case _ =>
            try new Box(n.toString)
            finally println("done")
    local.x + local.x

  def nulled: Box[Name] =
    lazy val local: Box[Name] = null.asInstanceOf[Box[Name]]
    local

  def captured(): Unit =
    lazy val name: Box[Name] = new Box(log("captured", new Name("captured")))
    lazy val meters = new Meters(log("meters", 1.5))
    class Local:
      def read: String = name.x.s + meters.value
      val later = () => name.x.s + meters.value
    val f = () => name.x.s
    println(f())
    println(new Local().read)
    println(new Local().later())

  def main(args: Array[String]): Unit =
    lazy val local: Box[Name] = new Box(log("name", new Name("n")))
    println(local.x.s)
    println(local.x.s)

    lazy val int: Box[Int] = new Box(log("int", 1))
    println(int.x + int.x)

    lazy val unit: Box[Unit] = new Box(log("unit", ()))
    println(unit.x)

    lazy val nested: Box[Box[Meters]] = new Box(new Box(new Meters(2.5)))
    println(nested.x.x.value)

    lazy val ints: Arr[Int] = new Arr(Array(1, 2, 3))
    println(ints.xs.sum)

    lazy val strings: Arr[String] = new Arr(Array("a", "b"))
    println(strings.xs.mkString)

    lazy val opt = new Opt("text").map(_.length)
    println(opt.get + 1)
    println(opt.isEmpty)
    val any: Any = opt
    println(any.isInstanceOf[Opt[?]])

    captured()
    println(generic("g"))
    println(generic(7))
    println((0 to 2).map(branches))
    val none: Any = nulled.x
    println(none)
