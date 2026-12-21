import scala.collection.immutable.TreeSeqMap

trait Middleware[-R]:
  def name: String
class HandlerAspect[-R, +Ctx](val name: String) extends Middleware[R]
class Tag[A]
object Tag:
  given any: [A] => Tag[A] = new Tag[A]

class ApplyContextAspect[-Env, +Err, Env0](routes: Routes[Env, Err]):
  def apply[Env1, Ctx <: Env](aspect: HandlerAspect[Env1, Ctx])(implicit tag: Tag[Ctx]): Routes[Env0 & Env1, Err] =
    new Routes("context " + aspect.name)

class Routes[-Env, +Err](val by: String):
  def @@[Env1 <: Env](aspect: Middleware[Env1]): Routes[Env1, Err] = new Routes("middleware " + aspect.name)
  def @@[Env0](aspect: HandlerAspect[Env0, Unit]): Routes[Env & Env0, Err] = new Routes("unit " + aspect.name)
  def @@[Env0, Ctx <: Env](aspect: HandlerAspect[Env0, Ctx])(implicit tag: Tag[Ctx]): Routes[Env0, Err] =
    new Routes("handler " + aspect.name)
  def @@[Env0]: ApplyContextAspect[Env, Err, Env0] = new ApplyContextAspect[Env, Err, Env0](this)

object Aspects:
  def main(args: Array[String]): Unit =
    val routes = new Routes[Any, Nothing]("plain")
    val aspect = new HandlerAspect[Any, Unit]("allow")
    val applied = routes @@ aspect
    println(applied.by)
    println(TreeSeqMap.empty(TreeSeqMap.OrderBy.Modification).orderedBy)
