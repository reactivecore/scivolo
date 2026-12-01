package exportslib

import scala.scalajs.js.annotation.*

trait Named {
  @JSExport
  def hi(): String = "hi"
  @JSExport
  def greet(x: Int): String = s"hi $x"
  @JSExport
  val size: Int = 3
  @JSExport
  def pad(s: String, n: Int = 2): String = s * n
}

class Base {
  @JSExport
  def base(): Int = 1
  @JSExport
  def twice(x: Int): Int = x * 2
  @JSExport
  def scaled(x: Int, by: Int = 10): Int = x * by
  @JSExport
  object Inner { val v = 7 }
}

@JSExportAll
class All {
  def a(): Int = 4
  val b: String = "b"
}
