trait X { def by(i: Int): String = "X" + i }
trait Y { def by(s: String): String = "Y" + s }
def p(x: Int | String): X = new X {}
def p(x: Int | Boolean): Y = new Y {}

@main def overloadmemberargs(): Unit = {
  println(p(1).by(2))
  println(p(1).by("2"))
}
