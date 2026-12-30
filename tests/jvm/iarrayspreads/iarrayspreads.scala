import java.util.concurrent.TimeUnit

def strings(xs: String*): String = xs.mkString(",") + xs.getClass.getSimpleName
def anys(xs: Any*): String = xs.mkString(",")
def over(xs: String*): String = "s" + xs.size
def over(n: Int, xs: String*): String = "i" + n + xs.size
def generic[T](xs: IArray[T]): String = String.format("%s", xs*)

object Own:
  opaque type Ints = Array[Int]
  opaque type Strings = Array[String]
  def ints: Ints = Array(1, 2)
  def texts: Strings = Array("a", "b")
  def shown: String = anys(ints*) + strings(texts*) + String.format("%s %s", texts*)

@main def iarrayspreads(): Unit =
  println(Own.shown)
  println(String.format("%s %s", Seq(1, "x")*))
  println(String.format("%s", IArray(5)*))
  println(String.format("%s %s %s", IArray(5, 6, 7)*))
  val ss = IArray("a", "b")
  println(String.format("%s %s", ss*))
  println(String.join("-", ss*))
  println(java.util.Arrays.asList(ss*))
  println(java.util.List.of(ss*).size)
  println(java.util.EnumSet.of(TimeUnit.DAYS, IArray(TimeUnit.HOURS)*).size)
  println(strings(ss*) + anys(IArray(1, 2)*) + over(ss*) + over(1, ss*))
  println(generic(IArray(1, 2)))
  println(String.format("%s", IArray(1, 2).map(_ + 1)*))
