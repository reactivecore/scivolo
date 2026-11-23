abstract class Denotation(val symbol: String)
abstract class SingleDenotation(symbol: String) extends Denotation(symbol)
class SymDenotation(symbol: String, val owner: String) extends SingleDenotation(symbol.toUpperCase)

object Use:
  inline def check(d: Denotation, inline f: String => Boolean): Boolean = d match
    case denot: SymDenotation => f(denot.symbol)
    case _ => false

object inlineprivateparams:
  def main(args: Array[String]): Unit =
    println(Use.check(SymDenotation("sym", "own"), _.startsWith("SY")))
    println(Use.check(SymDenotation("sym", "own"), _.startsWith("sy")))
