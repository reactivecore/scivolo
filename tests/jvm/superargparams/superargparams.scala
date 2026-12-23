abstract class Factory:
  def config: String

class Dispatcher(val id: String, val factory: Factory)

class Pinned(_id: String, _config: String)
    extends Dispatcher(_id, new Factory { override def config: String = _config + "!" })

class Ctor(p: AnyRef):
  val r = (Nil: Any) match
    case _: (p.type | String) => 1
    case _ => 2
  val f = (x: Any) => x match
    case _: p.type => "p"
    case _ => "no"

class InMethod(p: AnyRef):
  def t(x: Any): Int = x match
    case _: (p.type | String) => 1
    case _ => 2

class Local(p: AnyRef):
  val r =
    def g(x: Any) = x match
      case _: p.type => "g"
      case _ => "-"
    g(Nil) + g(None)

class Over(val p: AnyRef, s: Any):
  val r = s match
    case _: p.type => "r"
    case _ => "-"
  val f = (x: Any) => x match
    case _: p.type => "f"
    case _ => "-"
  val pf: PartialFunction[Any, String] = { case _: p.type => "pf" }
  def m(x: Any) = x match
    case _: p.type => "m"
    case _ => "-"

class Overriding(a: AnyRef) extends Over(a, a):
  override val p: AnyRef = Nil

object Superargparams:
  def fields(c: Class[?]): String = c.getDeclaredFields.map(_.getName).sorted.mkString(",")

  def main(args: Array[String]): Unit =
    println(new Pinned("a", "c").factory.config)
    val c = new Ctor(Nil)
    println((c.r, c.f(Nil), c.f(None)))
    val m = new InMethod(Nil)
    println((m.t("s"), m.t(1), m.t(Nil)))
    println(new Local(Nil).r)
    val o = new Overriding(None)
    println((o.r, o.f(None), o.f(Nil), o.pf.isDefinedAt(None), o.pf.isDefinedAt(Nil), o.m(None), o.m(Nil)))
    println(fields(classOf[Pinned]))
    println(fields(classOf[Ctor]))
    println(fields(classOf[InMethod]))
    println(fields(classOf[Local]))
