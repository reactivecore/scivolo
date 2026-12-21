class Outer(hidden: AnyRef) {
  val v = new Object
  private val p = new Object
  object O

  def ofParam(a: Any): Boolean = a.isInstanceOf[hidden.type]
  def ofPrivate(a: Any): (Boolean, Boolean) = (a.isInstanceOf[p.type], p.isInstanceOf[p.type])
  def lambda: Any => Boolean = a => a.isInstanceOf[v.type] || a.isInstanceOf[O.type]
  def self: Any => Boolean = a => a.isInstanceOf[this.type]

  class Inner {
    def test(a: Any): Boolean = a.isInstanceOf[v.type | O.type]
    def outer(a: Any): Boolean = a.isInstanceOf[Outer.this.type]
    def pattern: Any => String = {
      case _: (v.type | Outer.this.type) => "outer"
      case _: Inner.this.type => "inner"
      case _ => "other"
    }
  }
}

class Value(val text: String) extends AnyVal {
  def member(a: Any): Boolean = a.isInstanceOf[text.type]
  def self: Any => (Boolean, Boolean) = a => (a.isInstanceOf[this.type], a.isInstanceOf[text.type | Int])
}

object thissingletontests {
  def main(args: Array[String]): Unit = {
    val o = new Outer("hidden")
    println((o.ofParam("hidden"), o.ofParam(1), o.ofPrivate(1)))
    println(List[Any](o.v, o.O, o, 1).map(o.lambda))
    println(List[Any](o.v, o).map(o.self))

    val i = new o.Inner
    println(List[Any](o.v, o.O, o).map(a => (i.test(a), i.outer(a))))
    println(List[Any](o.v, o, i, 1).map(i.pattern))

    val value = new Value("text")
    println((value.member("text"), value.member("other")))
    println(List[Any](value, "text", 1).map(value.self))
  }
}
