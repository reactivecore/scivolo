class Period(val code: Int) extends AnyVal

object Period:
  def unapply(p: Period): Extractor = new Extractor(p.code)

  final class Extractor(private val code: Int) extends AnyVal:
    def isEmpty: false = false
    def get: this.type = this
    def _1 = code / 10
    def _2 = code % 10

def show(p: Period): String = p match
  case Period(a, b) if a == b => s"same $a"
  case Period(a, b)           => s"$a-$b"

@main def valthistype(): Unit =
  println(show(Period(42)))
  println(show(Period(33)))
  val e = new Period.Extractor(57)
  val g = e.get
  println(g._1 + g._2)
