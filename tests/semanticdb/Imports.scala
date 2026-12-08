package sdbimports

trait A:
  def f(i: Int): Int = i
  def f(b: Boolean): Boolean = b
  val v = 1
trait B:
  def f(s: String): String = s
  def g(s: String): String = s
class C extends A with B:
  def f(d: Double): Double = d
  def f(l: Long): Long = l
  def g(i: Int): Int = i
object O extends C:
  def f(c: Char): Char = c
  override def f(i: Int): Int = i + 1
  given Ordering[Int] = Ordering.Int
  given gs: String = "x"
  class K(x: Int)
  object M
  class N
  object N
  type T = Int
  object T

object Use:
  import O.f
  import O.{g => gg, K, M, N, T, v as vv}
  import O.given
  import O.{given String}
  import O.{gs, given}
  import O.*
  import scala.collection.immutable.List
  import scala.util.{Try, Success as Ok}
  import java.util.concurrent.atomic
  val r = f(1L) + gg(1) + vv
