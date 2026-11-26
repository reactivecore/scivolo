package q

import scala.language.implicitConversions

class U:
  def a: Int = lib.Inl.call
  def b(x: lib.Alias): Unit = ()
  def c: Int = summon[lib.Codec[Int]].code
  def d: lib.Wrapped = 3
  def e: lib.Codec[Int] = lib.Inl.summoned[lib.Codec[Int]]
