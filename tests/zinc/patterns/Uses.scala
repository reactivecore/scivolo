package q

import p.*

class U:
  self: Selfie =>
  def local(): Any =
    class L extends Base
    new L
  @Ann def annotated: Int = 1
  def typeAnnotated: Int @TypeAnn = 1
  def cls: Class[?] = classOf[Classy]
  def pat(i: Int): Int = i match
    case Ext(j) => j
    case _ => 0
  def cc(c: Any): Int = c match
    case CC(i) => i
    case _ => 0
  def s(x: S): Int = x match
    case S1() => 1
    case _ => 2
  def caught: Int =
    try 1
    catch case _: Thrown => 2
