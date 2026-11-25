import scala.util.matching.Regex.Match

class M:
  def end: Int = 0
  def end(i: Int): Int = i + 1
  def end(s: String): Int = s.length

enum Group:
  case Spec, Index

extension (m: M)
  def end(g: Group): Int = m.end(g.ordinal) * 10

class Checker:
  def early(m: Match): Int = Conversion(m).last(Group.Index)

  extension (descriptor: Match)
    def at(g: Group): Int = descriptor.start(g.ordinal)
    def end(g: Group): Int = descriptor.end(g.ordinal)

  final class Conversion(val descriptor: Match):
    def range(g: Group): String = s"${descriptor.at(g)}-${descriptor.end(g)}"
    def last(g: Group) = descriptor.end(g)

  def run(): String =
    val m = "(a)(bc)".r.findFirstMatchIn("xabc").get
    s"${Conversion(m).range(Group.Index)} ${early(m)}"

class G:
  val ensuring = 1
  override def toString = "G"

@main def extbesidenullary(): Unit =
  println(M().end(Group.Index))
  println(Checker().run())
  println(G().ensuring(true))
