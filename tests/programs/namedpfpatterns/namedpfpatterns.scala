object Ex:
  def unapply(s: String): Option[(len: Int)] = Some((len = s.length))

object namedpfpatterns:
  def main(args: Array[String]): Unit =
    val direct = "abc" match
      case Ex(len = n) => n + 1
    println(direct)
    val pf: PartialFunction[String, Int] = { case Ex(len = n) => n + 1 }
    println(pf.isDefinedAt("abc"))
    println(pf("abc"))
