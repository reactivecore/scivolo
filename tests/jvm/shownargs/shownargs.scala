//> using options -Yexplicit-nulls

object Fmt:
  opaque type Shown = Any
  object Shown:
    given [A: Show]: Conversion[A, Shown] = Show[A].show(_)

  sealed abstract class Show[-T]:
    def show(x: T): Shown

  object ShowAny extends Show[Any]:
    def show(x: Any): Shown = x

  class ShowImplicits4:
    given [X: Show]: Show[X | Null] with
      def show(x: X | Null) = if x == null then "null" else s"<$x>"

  class ShowImplicits3 extends ShowImplicits4:
    given Show[Product] = ShowAny

  object Show extends ShowImplicits3:
    inline def apply[A](using inline z: Show[A]): Show[A] = z
    given [X: Show]: Show[Seq[X]] with
      def show(x: Seq[X]) = x.map(_.toString).mkString("[", ", ", "]")
    given Show[Int] = ShowAny
    given Show[String] = ShowAny

  extension (sc: StringContext)
    def i(args: Shown*): String =
      sc.parts.zip(args.map(_.toString) :+ "").map(_ + _).mkString

import Fmt.*

class Sym(val n: String):
  type ThisName <: String
  def name: ThisName = n.asInstanceOf[ThisName]
class ClassSym(n: String) extends Sym(n):
  type ThisName = String
object NoSym extends Sym("<none>")

def describe(info: String | Null, xs: Set[Int]): String = i"set ${xs.toList} and $info"
def named(called: ClassSym | NoSym.type): String = i"${called.name} is called"

@main def shownargs =
  println(describe("a", Set(1, 2)))
  println(describe(null, Set(3)))
  println(named(ClassSym("C")))
  println(named(NoSym))
