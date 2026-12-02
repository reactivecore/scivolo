package superaccorder

trait Shows extends Any:
  def shown: String = "shown"

class Name(val s: String) extends AnyVal with Shows:
  override def shown: String = "[" + super.shown + "]"
