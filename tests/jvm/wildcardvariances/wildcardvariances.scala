import scala.language.experimental.into
import Conversion.into

class Inv[T](val t: T)
trait Sam[A] { def apply(x: Inv[? <: A]): Unit }

trait Abs { type T <: String; def mk: T }
class One extends Abs { type T = "a"; def mk: T = "a" }

class C { def m = 1 }

object K {
  def f(x: Abs): List[? <: x.T] = List(x.mk)
  val g = f
  def h(xs: List[? <: into[C]]): Int = xs.head.m
}

object Test {
  def main(args: Array[String]): Unit = {
    val f: Sam[? >: Int] = x => println(x.t + 1)
    f.asInstanceOf[Sam[Int]](Inv(41))
    val s: List[String] = K.g(One())
    println(s.head.length)
    println(K.h(List(C())))
  }
}
