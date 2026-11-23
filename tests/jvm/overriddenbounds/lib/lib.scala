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
