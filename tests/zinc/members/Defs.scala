package p

object Consts:
  final val K = 3
  inline val L = 4
  final val S = "s"

enum Color:
  case Red, Green

object Implicits:
  implicit class RichInt(val i: Int):
    def twice: Int = i * 2

class Item
object Ops:
  given ItemOps: AnyRef with
    extension (i: Item) def described: String = "item"

object Defaults:
  def v: Int = 1

class WithDefault:
  def f(x: Int = Defaults.v): Int = x

trait Greeter:
  def greet: String = "hi"

class Hidden
object Factory:
  def make: Hidden = new Hidden
  transparent inline def pick: Any = new Hidden

class Bound
class Holder:
  type Inner = Bound

object Interp:
  extension (sc: StringContext) def my(args: Any*): String = sc.parts.mkString

class Elem
object Seqs:
  def elems: List[Elem] = Nil
