package exportslib

import scala.scalajs.js.annotation.*

trait Named {
  @JSExport
  def hi(): String = "hi"
  @JSExport
  def greet(x: Int): String = s"hi $x"
  @JSExport
  val size: Int = 3
}

class Base {
  @JSExport
  def base(): Int = 1
  @JSExport
  def twice(x: Int): Int = x * 2
}
