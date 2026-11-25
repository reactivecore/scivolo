object Ints:
  extension (x: Int) def w(y: Int): String = "ext-int"
  extension (x: Any) def w(y: Int): String = "ext-any"
  def call = w(1)(2) + 1.w(2) + "x".w(2)

object Members:
  def m(x: Int): String = "member-int"
  extension (x: String) def m: String = "ext-str"
  def call = m(1) + m("s") + "s".m

object Clauses:
  def n(x: Any): String = "member-any"
  extension (x: String) def n(y: Int): String = "ext-str"
  def call = n(1) + n("s")(1)

def refs = eq(Predef) && !ne(Predef)
