def m(x: String): String = x
def two(n: Long, x: String): String = x + n
def three(x: String, a: Int, l: Long): String = x + a + l
def sum(xs: Int*): Int = xs.sum
def yes: Boolean = true
def text: Any = "s"

class Pair(val x: String, val n: Long)
class Base(val x: String)
class Direct extends Base(??? : Nothing)
class Branch(b: Boolean) extends Base(if b then "t" else (??? : Nothing))
class Caught(val x: String, val n: Int)
class Catching(b: Boolean)
    extends Caught("k", try if b then 1 else (??? : Nothing) catch case _: NotImplementedError => 3)
class Field { var s: Long = 4 }

def flag(b: Boolean): Boolean = b

def nie(body: => Any): Unit =
  println(try body catch case e: NotImplementedError => "nie")

def cleanup: String = try m("a") finally m(??? : Nothing)

class Meter(val value: Double) extends AnyVal

def afterLoop(in: String, o: Option[String]): String =
  if in.isEmpty then in
  else
    var n = 0
    while n < 5 do
      n += 1
      n match
        case 1 if o.exists(_.isEmpty) => println("empty")
        case _ if o.exists(_ == "b") || n == 2 => println("b" + n)
        case _ =>
    try in + n
    catch case e: StackOverflowError => in

@main def nothingoperands(): Unit =
  println(try m(??? : Nothing) catch case _: NotImplementedError => "nie")
  println(try two(1, ??? : Nothing) catch case _: NotImplementedError => "nie")
  println(try three(??? : Nothing, 1, 2) catch case _: NotImplementedError => "nie")
  println("p" + (try m(??? : Nothing) catch case _: NotImplementedError => "nie") + "q")
  println(try m(try m(??? : Nothing) finally println("f1")) catch case _: NotImplementedError => "nie" finally println("f2"))
  println(try m(m("b") + (try m(??? : Nothing) catch case _: NotImplementedError => "in")) catch case _: Error => "nie")
  println(try if yes && (??? : Nothing) then "a" else "b" catch case _: NotImplementedError => "nie")
  println(try text == (??? : Nothing) catch case _: NotImplementedError => "nie")
  println(try m(if yes then ??? else throw Exception()) catch case _: NotImplementedError => "nie")
  val strings = Array("a")
  println(try strings(??? : Nothing) catch case _: NotImplementedError => "nie")
  println(try { strings(0) = (??? : Nothing); "x" } catch case _: NotImplementedError => "nie")
  println(try sum(1, ??? : Nothing, 3) catch case _: NotImplementedError => "nie")
  val field = Field()
  nie { field.s = (??? : Nothing) }
  nie(Pair(??? : Nothing, 5).x)
  nie(Direct().x)
  nie(Branch(false).x)
  nie(Catching(false).n)
  nie((??? : Nothing).toString)
  nie(strings.synchronized(m(??? : Nothing)))
  nie(cleanup)
  nie((??? : Nothing).isInstanceOf[String])
  var i = 0
  while i < 3 do
    println(try m(if i == 1 then "one" else (??? : Nothing)) catch case _: NotImplementedError => "nie" + i)
    i += 1
  val meters = new Array[Meter](2)
  meters(0) = new Meter(1.5)
  meters(1) = meters(0)
  println(meters(1).value)
  println(afterLoop("a", Some("b")))
  nie(strings(if yes then (??? : Nothing) else throw Exception()))
  nie { strings(try (??? : Nothing) finally print("f")) = "b" }
  nie(new Array[Int](text match { case "s" => ???; case _ => throw Exception() }))
  nie(Array.ofDim[Int](2, try ??? catch case _: MatchError => ???).length)
  println(try (None: Option[Nothing]).get.isInstanceOf[String] catch case _: NoSuchElementException => "none")
  println((Some(null): Option[Null]).get.isInstanceOf[String])
  nie(two(??? : Nothing, try "1" catch case _: IllegalStateException => "2"))
  nie((??? : Long) + (try 1L catch case _: IllegalStateException => 2L))
  nie(two(??? : Nothing, "a" + (1 + sum(try 1 catch case _: IllegalStateException => 2))))
  nie((??? : Int) + (if try flag(true) catch case _: IllegalStateException => false then 1L else 2L))
  nie((??? : Int) match { case 0 => "a"; case 1 | 3 => "b"; case _ => "c" })
  nie((if false then 1 else ???) * sum(2))
  nie(sum(2) > (if false then 1 else ???))
  nie(???.getClass.getMethods.length)
