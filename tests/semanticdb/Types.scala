package sdb6.types

import scala.annotation.{nowarn, tailrec}

class ann[T](x: T) extends scala.annotation.StaticAnnotation
class plain extends scala.annotation.StaticAnnotation

object Types {
  @deprecated("old", "1.0") val a: Int = 1
  @nowarn val b: String = "s"
  @ann[Int](1) var c: List[Int] = Nil
  @plain @ann("x") def d(x: Int): Int = x
  @tailrec final def loop(n: Int): Int = if n == 0 then 0 else loop(n - 1)
  final val k = 42
  final val kn = -7
  final val kl = 42L
  final val kc = 'c'
  final val kd = 1.5
  final val kf = -2.5f
  final val kb = true
  final val ks = "lit"
  final val kz = 0
  val n: Null = null
  val u: Unit = ()
  val tuple: (Int, String) = (1, "a")
  val fn: Int => String = _.toString
  val inter: Serializable & Product = Nil
  val union: Int | String = 1
  val opt: Option[? <: AnyRef] = None
  val str: java.lang.String = ""
  val self: this.type = this
  val single: a.type = a
  val pre: scala.collection.immutable.List[Int] = Nil
  val inner: Types.Inner = new Inner
  class Inner { val outer: Types.type = Types; val me: Inner.this.type = this }
  val arr: Array[Int] = Array(1)
  val cls = classOf[String]
  def m(x: Int*)(y: => Int): Unit = ()
  def local(): Int = { val l: Inner = new Inner; @nowarn val l2 = l; 1 }
  inline def il(inline x: Int, inline y: => Int, inline zs: Int*): Int = x + y
  class K { object M { class C; object N { class D } }; val c: M.C = new M.C; val d: M.N.D = new M.N.D }
}
