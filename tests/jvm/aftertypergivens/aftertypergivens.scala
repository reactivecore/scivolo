import scala.compiletime.*
import scala.compiletime.testing.*
trait Mark[A] { def found: String }
trait Lone[A]
case class Wrap[A](s: String)
object Wrap { transparent inline given wrap[A]: Wrap[A] = new Wrap[A](summonFrom { case m: Mark[A] => "itself"; case _ => "nothing" }) }
class Plain[A](s0: => String) { def s = s0 }
object Plain { inline given plain[A]: Plain[A] = new Plain[A](summonFrom { case m: Mark[A] => "itself"; case _ => "nothing" }) }
case class Arg[A](s: String)
object Arg { inline given arg[A](using p: Plain[A], w: Wrap[A]): Arg[A] = new Arg[A](p.s + w.s) }
/** Givens that find themselves in searches after the typer, and not while typing. */
object aftertypergivens {
  def mark[A](f: => String): Mark[A] = new Mark[A] { def found = f }
  inline def viaWrap[A]: Mark[A] = mark[A](summonInline[Wrap[A]].s)
  inline def viaPlain[A]: Mark[A] = mark[A](summonInline[Plain[A]].s)
  inline def viaArg[A]: Mark[A] = mark[A](summonInline[Arg[A]].s)
  transparent inline def tWrap[A]: Mark[A] = mark[A](summonInline[Wrap[A]].s)
  transparent inline def tPlain[A]: Mark[A] = mark[A](summonInline[Plain[A]].s)
  inline def checks[A]: Mark[A] = mark[A](typeChecks("summon[Mark[Int]]").toString)
  transparent inline def tChecks[A]: Mark[A] = mark[A](typeChecks("summon[Mark[String]]").toString)
  inline def nested[A]: Mark[A] = viaT[A]
  transparent inline def viaT[A]: Mark[A] = mark[A](summonFrom { case m: Mark[A] => "itself"; case _ => "nothing" })
  transparent inline def tNested[A]: Mark[A] = viaN[A]
  inline def viaN[A]: Mark[A] = mark[A](summonFrom { case m: Mark[A] => "itself"; case _ => "nothing" })
  inline def matched[A](inline b: Boolean): Mark[A] = inline b match { case true => viaT[A]; case false => viaN[A] }
  inline def condT[A]: Boolean = summonFrom { case m: Mark[A] => true; case _ => false }
  transparent inline def ifT[A]: Mark[A] = inline if condT[A] then mark[A]("itself") else mark[A]("nothing")
  inline def ifN[A]: Mark[A] = inline if condT[A] then mark[A]("itself") else mark[A]("nothing")
  def byArg[A](using w: Wrap[A]): Mark[A] = mark[A](w.s)
  def byPlain[A](using w: Plain[A]): Mark[A] = mark[A](w.s)
  given g1: Mark[Byte] = viaWrap[Byte]
  given g2: Mark[Short] = viaPlain[Short]
  given g3: Mark[Long] = viaArg[Long]
  given g4: Mark[Char] = tWrap[Char]
  given g5: Mark[Float] = tPlain[Float]
  given g6: Mark[Int] = checks[Int]
  given g7: Mark[String] = tChecks[String]
  given g8: Mark[Double] = nested[Double]
  given g9: Mark[Unit] = tNested[Unit]
  given g10: Mark[Boolean] = matched[Boolean](true)
  given g11: Mark[List[Int]] = matched[List[Int]](false)
  given g12: Mark[List[Long]] = ifT[List[Long]]
  given g13: Mark[List[Byte]] = ifN[List[Byte]]
  given g14: Mark[List[Char]] = byArg[List[Char]]
  given g15: Mark[List[Short]] = byPlain[List[Short]]
  given g16: Mark[Set[Int]] = mark[Set[Int]](typeChecks("summon[Mark[Set[Int]]]").toString)
  given m1: Mark[Set[Long]] = { def x = viaN[Set[Long]]; def y = viaT[Set[Long]]; mark(x.found + y.found) }
  given m2[A]: Mark[Option[A]] = mark(viaN[Option[A]].found + viaT[Option[A]].found)
  inline def errors: String = typeCheckErrors("{ given z: Lone[Int] = summon[Lone[Int]]; z }").map(_.message).mkString
  transparent inline def tErrors: String = typeCheckErrors("{ given z: Lone[Int] = summon[Lone[Int]]; z }").map(_.message).mkString
  def main(args: Array[String]): Unit = {
    println("viaWrap " + summon[Mark[Byte]].found)
    println("viaPlain " + summon[Mark[Short]].found)
    println("viaArg " + summon[Mark[Long]].found)
    println("tWrap " + summon[Mark[Char]].found)
    println("tPlain " + summon[Mark[Float]].found)
    println("checks " + summon[Mark[Int]].found)
    println("tChecks " + summon[Mark[String]].found)
    println("nested " + summon[Mark[Double]].found)
    println("tNested " + summon[Mark[Unit]].found)
    println("matchedT " + summon[Mark[Boolean]].found)
    println("matchedN " + summon[Mark[List[Int]]].found)
    println("ifT " + summon[Mark[List[Long]]].found)
    println("ifN " + summon[Mark[List[Byte]]].found)
    println("byArg " + summon[Mark[List[Char]]].found)
    println("byPlain " + summon[Mark[List[Short]]].found)
    println("typeChecks0 " + summon[Mark[Set[Int]]].found)
    println("block " + summon[Mark[Set[Long]]].found)
    println("errors " + errors)
    println("tErrors " + tErrors)
    println("poly " + summon[Mark[Option[Int]]].found)
  }
}
