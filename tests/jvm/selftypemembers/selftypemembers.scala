import scala.quoted.*

trait SelfOptionSupport {
  type Q <: Quotes
  protected val quotes: Q
}

trait SelfMacroHelpers { self: SelfOptionSupport =>
  type Q <: Quotes
  protected val quotes: Q

  import quotes.reflect.*

  def name(t: TypeRepr): String = t.typeSymbol.name
}

trait SelfOS {
  type V <: AnyRef
  def os: String = "os"
}

trait SelfMH { self: SelfOS =>
  type V <: AnyRef
  val v: V
  def both: String = os + v
}

object selftypemembers {
  def main(args: Array[String]): Unit = {
    val m = new SelfMH with SelfOS { type V = String; val v = "v" }
    println(m.both + m.v.length)
  }
}
