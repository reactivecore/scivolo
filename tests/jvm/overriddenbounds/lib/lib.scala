package ptlib

class Name(val s: String)

trait Lambda:
  type ThisName <: Name
  def paramNames: List[ThisName]

trait Bound:
  type BT <: AnyRef
  val binder: BT

abstract class Ref extends Bound:
  type BT <: Lambda
  def n: Int
  def paramName: binder.ThisName = binder.paramNames(n)

object L extends Lambda:
  type ThisName = Name
  val paramNames = List(Name("a"), Name("b"))

class R(val n: Int) extends Ref:
  type BT = Lambda
  val binder: Lambda = L

class Chars:
  type N = String
  def n: N = "outer"

class Arrays:
  type N = Array[Char]
  def n: N = Array('i')

abstract class Outer:
  type BT <: Chars
  def mk: BT
  class Inner:
    val binder: BT = mk
    def name: binder.N = binder.n
  class Inner2 extends Inner:
    type BT = Arrays
