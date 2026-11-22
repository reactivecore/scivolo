import scala.reflect.ClassTag

case class S[T](name: String, default: T, help: String = "", x: Int = 0)(val idx: Int)(using ct: ClassTag[T]):
  def show = s"$name $default $help $x $idx $ct"

def pre(n: String) = { println(s"pre $n"); "-" + n }
def publish[T](f: Int => S[T]): S[T] = { println("publish"); f(7) }

class Ctx
class Name(val s: String):
  def toTermName: Name = { println("toTerm"); this }

extension [N <: Name](name: N)
  def expanded(base: String, sep: String = "$$")(using Ctx): N = { println(s"${name.s}$sep$base"); name }

def expandedOf(n: Name)(using Ctx): Name = n.toTermName.expanded("O")

@main def liftedeta =
  println(publish(S(pre("a"), true, x = 3)).show)
  given Ctx = Ctx()
  println(expandedOf(Name("b")).s)
