//> using dep org.scala-lang:scala-reflect:2.13.16
package implicitmacros

import scala.language.experimental.macros
import scala.language.implicitConversions
import scala.reflect.macros.blackbox.Context

class Nat(val n: Int)

object Nat {
  implicit def apply(i: Int): Nat = macro Impl.nat
  implicit def natOps(n: Nat): NatOps = new NatOps(n)
}

class NatOps(n: Nat) {
  def twice: Int = n.n * 2
}

case class Show[T](text: String)

trait LowShow {
  implicit def fallback[T]: Show[T] = Show("fallback")
}

object Show extends LowShow {
  implicit def materialize[T]: Show[T] = macro Impl.show[T]
}

case class Only[T](text: String)

object Only {
  implicit def materialize[T]: Only[T] = macro Impl.only[T]
}

case class Unclear[T](text: String)

object Unclear {
  implicit def one[T]: Unclear[T] = Unclear("one")
  implicit def two[T]: Unclear[T] = Unclear("two")
}

case class Needy[T](text: String)

trait LowNeedy {
  implicit def fallback[T]: Needy[T] = Needy("fallback")
}

object Needy extends LowNeedy {
  implicit def materialize[T](implicit u: Unclear[T]): Needy[T] = macro Impl.needy[T]
}

class Source

class Target(val text: String)

object NeedyViews {
  implicit def toTarget(s: Source)(implicit u: Unclear[Int]): Target = macro Impl.target
}

object LowViews {
  implicit def plainTarget(s: Source): Target = new Target("fallback")
}

object Extract {
  def unapply(i: Int): Option[Int] = macro Impl.extract
}

class Meters(val n: Int)

object Views {
  implicit def toMeters(i: Int): Meters = macro Impl.meters
  implicit def toFunction: Int => Meters = macro Impl.function
}

object PlainViews {
  implicit def plainMeters(i: Int): Meters = new Meters(i + 100)
}

object Calls {
  def one: Int = macro Impl.one
  def pick(i: Int): String = "plain"
  def pick(s: String): String = macro Impl.pick
  def function: Int => Int = macro Impl.intFunction
}

trait Mixed {
  def plain: Int = 1
  def generated: Int = macro Impl.one
}

abstract class Based {
  def plain: Int = 2
  def generated: Int = macro Impl.one
}

object Impl {
  def nat(c: Context)(i: c.Tree): c.Tree = { import c.universe._; q"new _root_.implicitmacros.Nat($i)" }
  def show[T](c: Context): c.Tree = { import c.universe._; q"""_root_.implicitmacros.Show("macro")""" }
  def only[T](c: Context): c.Tree = { import c.universe._; q"""_root_.implicitmacros.Only("macro")""" }
  def needy[T](c: Context)(u: c.Tree): c.Tree = { import c.universe._; q"""_root_.implicitmacros.Needy("macro")""" }
  def target(c: Context)(s: c.Tree)(u: c.Tree): c.Tree = {
    import c.universe._
    q"""new _root_.implicitmacros.Target("macro")"""
  }
  def extract(c: Context)(i: c.Tree): c.Tree = { import c.universe._; q"_root_.scala.Some($i)" }
  def meters(c: Context)(i: c.Tree): c.Tree = { import c.universe._; q"new _root_.implicitmacros.Meters($i)" }
  def function(c: Context): c.Tree = {
    import c.universe._
    q"(i: _root_.scala.Int) => new _root_.implicitmacros.Meters(i)"
  }
  def one(c: Context): c.Tree = { import c.universe._; q"1" }
  def pick(c: Context)(s: c.Tree): c.Tree = { import c.universe._; q"$s" }
  def intFunction(c: Context): c.Tree = { import c.universe._; q"(i: _root_.scala.Int) => i" }
}
