object Ex:
  def unapply(s: String): Option[(len: Int)] = Some((len = s.length))

object Obj:
  val v = 3

class Fields(w: Int):
  private val v = 3
  4 match
    case this.v => println("v")
    case _ => println("other")
  4 match
    case this.w => println("w")
    case _ => println("other")

object namedbackquoted:
  inline def inlined(x: Int): String = 4 match
    case `x` => "x"
    case _ => "other"

  def main(args: Array[String]): Unit =
    val three = 3
    "abcd" match
      case Ex(len = `three`) => println("three")
      case _ => println("other")
    "abc" match
      case Ex(len = `three`) => println("three")
      case _ => println("other")
    Fields(3)
    Fields(4)
    println(inlined(three) + " " + inlined(Obj.v) + " " + inlined(4))
