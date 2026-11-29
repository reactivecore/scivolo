// An erased value defined by `caps.unsafe.unsafeErasedValue` and passed to an erased parameter.
import scala.language.experimental.erasedDefinitions

class Ev

object Test {
  erased val ev: Ev = caps.unsafe.unsafeErasedValue
  def use(erased e: Ev): String = "used"
  val used = use(ev)
}
