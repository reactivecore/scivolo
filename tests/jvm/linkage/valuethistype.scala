package valuethistype

final class Ex(private val code: Int) extends AnyVal:
  def get: this.type = this
  def one = code / 10

object Ex

object Main:
  def run(): Int =
    val e = new Ex(57)
    val g = e.get
    g.one
