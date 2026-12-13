package valuevars

class Name(val text: String) extends AnyVal
class Elems(private val elems: Array[AnyRef | Null]) extends AnyVal:
  def size: Int = elems.length
class Id(val i: Int) extends AnyVal
class Box[A](val a: A) extends AnyVal

object Contexts:
  class Fresh:
    private var _elems: Elems = scala.compiletime.uninitialized
    private var _id: Id = Id(0)
    private var _box: Box[Int] = Box(0)
    def elems: Elems = _elems
    def set(e: Elems): this.type = { this._elems = e; this }
  object Fresh:
    def initial(e: Elems): String =
      val c = new Fresh
      c._elems = e
      c._id = Id(5)
      c._box = Box(6)
      s"${c._elems.size} ${c._id.i} ${c._box.a}"

trait Vars:
  var name: Name = Name("a")
  var id: Id = Id(1)
  val fixed: Name = Name("f")
  private var hidden: Id = Id(2)
  def swap(): Int = { hidden = Id(hidden.i + 1); hidden.i }
trait Gen[A](init: A):
  var v: A = init
  val w: A = init
class C extends Vars
class D extends Gen[Name](Name("d"))
class E extends Gen[Id](Id(8))

object Main:
  def main(args: Array[String]): Unit =
    println(new Contexts.Fresh().set(Elems(new Array[AnyRef | Null](3))).elems.size)
    println(Contexts.Fresh.initial(Elems(new Array[AnyRef | Null](4))))
    val c = new C
    c.name = Name("b")
    c.id = Id(c.id.i + 10)
    println(s"${c.name.text} ${c.id.i} ${c.fixed.text} ${c.swap()}")
    val d = new D
    d.v = Name(d.v.text + "!")
    println(s"${d.v.text} ${d.w.text}")
    val e = new E
    e.v = Id(e.v.i + 1)
    println(s"${e.v.i} ${e.w.i}")
