package sdb2

import scala.util.boundary

class C[T](val p: Int, var q: String):
  def this(p: Int) = this(p, "")
  def f(x: Int): Int = x
  def f(x: String): Int = 0
  def f[U](x: U, y: T): Int = 1
  var v = 1
  def v(x: Int): Int = x
  val w = 2
  type A = Int
  object O
  def `odd name`(x: Int): Int = x

object C:
  def f(x: Int): Int = x

case class K(a: Int)

def top(x: Int): Int = x

object Calls:
  val c = new C[String](1)
  val c2 = new C[String](1, "")
  val f0 = c.f(1)
  val f1 = c.f("")
  val f2 = c.f(1, "")
  val f3 = c.v(1)
  val f4 = c.v
  val f5 = c.`odd name`(1)
  val f6 = C.f(1)
  val i1 = 1 + 2
  val i2 = 1 + 2L
  val i3 = 1 + 2.0
  val i4 = 1 + "s"
  val i5 = 1.toLong
  val s1 = "abc".substring(1)
  val s2 = "abc".substring(1, 2)
  val s3 = "abc".indexOf("b", 1)
  val m1 = Math.max(1, 2)
  val m2 = Math.max(1L, 2L)
  val m3 = Integer.MAX_VALUE
  val m4 = Integer.toString(1, 2)
  val m5 = Integer.valueOf("1")
  val sb = new java.lang.StringBuilder().append(1)
  val b1 = boundary { boundary.break(1) }
  val k = K(1).copy(a = 2)
  val bx = scala.runtime.BoxesRunTime.boxToInteger(1)
  val st = scala.runtime.Statics.mix(1, 2)
  val pr = println(1)
  val tp = (1, 2)._1
  val ls = List(1).foldLeft(0)(_ + _)
  val ar = Array(1, 2)
  val t = top(1)
  val o = c.O
  val loc = { val a = 1; def g(y: Int) = y + a; g(a) }
