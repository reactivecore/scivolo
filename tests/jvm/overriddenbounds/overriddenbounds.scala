import ptlib.*

@main def overriddenbounds(): Unit =
  val (a, b, c): (Ref, Ref, Ref) = (R(0), R(0), R(1))
  println(a.paramName eq b.paramName)
  println(a.paramName eq c.paramName)
  println(a.paramName.s + c.paramName.s)
  val o = new Outer:
    type BT = Chars
    def mk = Chars()
  val i = new o.Inner2
  println(i.name.length)
