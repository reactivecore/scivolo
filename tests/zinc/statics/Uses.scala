package q

import p.Inl.given

class U:
  def a: Int = p.J.twice(p.J.K)
  def b: Any = new p.J.Nested
  def c: Any = p.Inl.make
  def d: Any = summon[p.Given]
  def e: Any = p.Inl.old
  def f: Any = java.util.Collections.emptyList[String]()
