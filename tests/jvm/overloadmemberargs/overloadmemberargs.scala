import scala.language.implicitConversions

trait X { def by(i: Int): String = "X" + i }
trait Y { def by(s: String): String = "Y" + s }
def p(x: Int | String): X = new X {}
def p(x: Int | Boolean): Y = new Y {}

class W(val i: Int)
object W { implicit def fromInt(i: Int): W = new W(i) }
trait U { def by(w: W): String = "U" + w.i }
trait V { def by(a: Any): String = "V" + a }
def q(x: Int | String): U = new U {}
def q(x: Int | Boolean): V = new V {}

@main def overloadmemberargs(): Unit = {
  println(p(1).by(2))
  println(p(1).by("2"))
  println(q(1).by(3))
}
