import lib.*

class Named(name: String) extends Spec:
  type Env = String
  def boot: Layer[Any, String] = new Layer(name)

@main def inheritedtypemembers(): Unit =
  val specs: Seq[Spec] = Seq(Named("a"), Named("b"))
  val first: Layer[Any, Any] = specs.map(_.boot).head
  println(first.name)
  println(specs.map(_.boot).map(_.name))
