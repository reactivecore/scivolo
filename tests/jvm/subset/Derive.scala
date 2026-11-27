package subset

import scala.compiletime.{constValue, erasedValue, summonInline}
import scala.deriving.Mirror

trait Arity[A]:
  def arity: Int
  def names: List[String]

object Arity:
  inline def labels[L <: Tuple]: List[String] = inline erasedValue[L] match
    case _: EmptyTuple => Nil
    case _: (h *: t) => constValue[h].toString :: labels[t]

  inline def derived[A](using m: Mirror.Of[A]): Arity[A] = new Arity[A]:
    def arity: Int = constValue[Tuple.Size[m.MirroredElemTypes]]
    def names: List[String] = labels[m.MirroredElemLabels]

case class Pair(left: Int, right: String) derives Arity

transparent inline def pick(inline b: Boolean): Any = inline if b then 1 else "one"

inline def display[A](a: A): String = summonInline[Show[A]].show(a)

class Box[A](protected val content: A):
  protected def peek: A = content
  def get: A = content

object Exports:
  private val impl = Box[String]("boxed")
  export impl.{content as _, *}
  def size: Int = 3

package object legacy:
  val version: Int = 2
  def bump(x: Int): Int = x + version
