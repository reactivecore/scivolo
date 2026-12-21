import scala.annotation.static

class Holder
object Holder:
  @static val low: String = "low"
  @static val other: String = "other"
  final val CONST = "const"

def stream(s: java.io.PrintStream): String = s match
  case System.err => "err"
  case System.out => "out"
  case _ => "other"

def holder(s: String): String = s match
  case Holder.low => "low"
  case Holder.other => "other"
  case Holder.CONST => "const"
  case _ => "none"

def order(c: java.util.Comparator[String]): String = c match
  case String.CASE_INSENSITIVE_ORDER => "insensitive"
  case _ => "other"

@main def Test(): Unit =
  println(stream(System.out))
  println(stream(System.err))
  println(stream(new java.io.PrintStream(new java.io.ByteArrayOutputStream)))
  println(holder("other"))
  println(holder("low"))
  println(holder("const"))
  println(holder("x"))
  println(order(String.CASE_INSENSITIVE_ORDER))
  println(order(java.util.Comparator.naturalOrder[String]))
  println(System.out eq System.err)
  println(System.out eq System.out)
