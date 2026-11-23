enum Name:
  case Simple(s: String)
  case Expanded(prefix: Name, last: Name)

  def replace(f: PartialFunction[Name, Name]): Name =
    if f.isDefinedAt(this) then f(this)
    else this match
      case Expanded(p, l) => Expanded(p.replace(f), l.replace(f))
      case _ => this

object Test:
  def unmangle(n: Name, suffix: String): Name =
    n.replace {
      case Name.Simple(s) if s.endsWith("$") =>
        Name.Simple(s.stripSuffix("$") + suffix)
      case Name.Expanded(prefix, last) =>
        last.replace { case Name.Simple(kernel) =>
          Name.Expanded(prefix, Name.Simple(kernel + suffix))
        }
    }

  def main(args: Array[String]): Unit =
    println(unmangle(Name.Simple("a$"), "!"))
    println(unmangle(Name.Simple("a"), "!"))
    println(unmangle(Name.Expanded(Name.Simple("p"), Name.Simple("k")), "?"))
    val pf: PartialFunction[Int, PartialFunction[Int, Int]] = { case x if x > 0 => { case y if y > x => y - x } }
    println(pf.isDefinedAt(0))
    println(pf(2).isDefinedAt(1))
    println(pf(2)(5))
