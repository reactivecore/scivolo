class Suite {
  def test(name: String)(body: => Any): Unit = { body; () }
  test("argument") {
    enum Direction { case North, South }
    println(Direction.valueOf("South"))
    println(try Direction.valueOf("Up") catch { case e: IllegalArgumentException => e.getMessage })
  }
  test("type parameter") {
    enum Opt[+T] { case Full(x: T); case Nil }
    println(Opt.Full(1) == Opt.Full(1)); println(Opt.Nil)
  }
  test("two in one class") {
    enum Color(val rgb: Int):
      case Red extends Color(1)
      case Green extends Color(2)
    println(Color.values.map(_.rgb).sum)
  }
  { enum Block { case A }; println(Block.A) }
  val inVal = { enum InVal { case B }; InVal.B.toString }
  println(inVal)
  def inMethod = { enum InMethod { case C }; InMethod.C.ordinal }
  println(inMethod)
}
object Obj { List(1).foreach { i => enum InLambda { case D }; println(InLambda.D.toString + i) } }
class Base(val x: Any)
class Sub extends Base({ enum InSuper { case P, Q }; InSuper.Q })
class Members {
  def run(body: => Any): Any = body
  enum Same { case Loc; case Both(i: Int) }
  run {
    enum Same { case Loc; case Both(i: Int) }
    for (x <- List[Any](Same.Loc, Same.Both(1))) println(x.isInstanceOf[Members.this.Same])
    println((Same.Loc: Any).getClass.getSuperclass.getName)
  }
  println((Same.Loc: Any).getClass.getSuperclass.getName)
}
object enumsinclassbodies {
  def main(args: Array[String]): Unit = { new Suite; Obj; println((new Sub).x); new Members; () }
}
