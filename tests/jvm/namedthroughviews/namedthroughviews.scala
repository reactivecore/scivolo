import scala.language.implicitConversions

/** Calls with named arguments the method of the qualifier lacks and that of its conversion has. */
case class Arguments(s: String)
case class Spec(fragments: String, arguments: Arguments = Arguments(""))
case class Fragment(d: String) {
  def put(x: Int): String = "own " + x
  def put(x: String): String = "own string " + x
  def at(using n: Int)(z: Int): String = "at " + n + " " + z
}
class Wide(f: Fragment) { def only(z: Int): String = "only " + z; def at(z: Int): String = "wide at " + z }
object Fragment {
  given toSpec: Conversion[Fragment, Spec] = f => Spec(f.d)
  implicit def wide(f: Fragment): Wide = new Wide(f)
}
object namedthroughviews {
  def main(args: Array[String]): Unit = {
    val f = Fragment("f")
    println(f.copy(arguments = Arguments("a")))
    println(f.copy(d = "own"))
    println(f.copy(fragments = "x", arguments = Arguments("b")))
    println(f.put(x = 1)); println(f.only(z = 3))
    given Int = 2
    println(f.at(z = 5))
  }
}
