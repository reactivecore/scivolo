//> using scala 3.9.0
import scala.language.implicitConversions

class Base(val n: Int)
class Impl(n: Int) extends Base(n)
class Shown(val s: String)
trait Named:
  def name: String

object Units:
  opaque type Meter <: Base = Impl
  def meter(n: Int): Meter = Impl(n)

enum Key[T]:
  case IntKey extends Key[Int]

object Views:
  implicit def baseShown(b: Base): Shown = Shown("base" + b.n)
  implicit def namedShown(n: Named): Shown = Shown("named " + n.name)
  implicit def intShown(i: Int): Shown = Shown("int" + i)
  implicit def pairShown(p: (Int, Int)): Shown = Shown("pair" + (p._1 + p._2))

object JavaViews:
  implicit def charsShown(c: CharSequence): Shown = Shown("chars " + c.length)
  implicit def cloneableShown(c: Cloneable): Shown = Shown("cloneable")

trait Member:
  type P
  implicit def memberShown(p: => P): Shown = Shown("member")
object Members extends Member:
  type P = Base

import Views.given
import Views.*

class Doc:
  self: Named =>
  def shown: Shown = this

def bounded[T <: Base](t: T): Shown = t
def keyed[T](k: Key[T], t: T): Shown = k match
  case Key.IntKey => t

@main def viewparamclasses(): Unit =
  val m: Shown = Units.meter(3)
  println(m.s)
  println((new Doc with Named { def name = "doc" }).shown.s)
  println(bounded(Impl(4)).s)
  println(keyed(Key.IntKey, 5).s)
  val t: Int *: Int *: EmptyTuple = (1, 2)
  val p: Shown = t
  println(p.s)
  println((6: Shown).s)
  locally:
    import JavaViews.*
    val sb: Shown = new java.lang.StringBuilder("ab")
    val arr: Shown = Array(1)
    println(sb.s + " " + arr.s)
  locally:
    import Members.memberShown
    println((Impl(7): Shown).s)
