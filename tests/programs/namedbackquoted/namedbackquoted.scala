object Ex:
  def unapply(s: String): Option[(len: Int)] = Some((len = s.length))

object namedbackquoted:
  def main(args: Array[String]): Unit =
    val three = 3
    "abcd" match
      case Ex(len = `three`) => println("three")
      case _ => println("other")
    "abc" match
      case Ex(len = `three`) => println("three")
      case _ => println("other")
