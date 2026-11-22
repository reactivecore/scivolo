class Trace(val s: String)
class Ctx

object Objects:
  case class ObjectRef private (klass: String)(using Trace):
    def show = "ObjectRef(" + klass + ")"

  object ObjectRef:
    def apply(klass: String)(using Ctx, Trace): ObjectRef =
      println("user apply")
      new ObjectRef(klass)

  def run(using Ctx) =
    given Trace = Trace("t")
    val obj = ObjectRef("c")
    println(obj.show)

@main def privatecaseapply =
  given Ctx = Ctx()
  Objects.run
