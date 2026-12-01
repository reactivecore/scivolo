import scala.scalajs.js
import scala.scalajs.js.annotation.*

class OverridesBase extends exportslib.Base {
  @JSExport // error
  override def base(): Int = 2
  @JSExport("twice") // error
  def other(x: Int): Int = x
  @JSExport
  def twice(s: String): String = s
}

class OverridesTrait extends exportslib.Named {
  @JSExport // error
  override def hi(): String = "ho"
  @JSExport // error
  override val size: Int = 4
}
