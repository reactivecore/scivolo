// A `try` statement in the body of an anonymous class inside closures and by-name arguments, whose
// handler reads its pattern's variable and values of the methods around it, as in Pekko's
// `ActorThreadSpec`.
class Context:
  def children: List[Int] = throw new UnsupportedOperationException("no access")
  def spawn(b: Behavior[String]): Unit = b.start(this)

abstract class Behavior[T]:
  def start(context: Context): Unit = ()

object Behavior:
  def setup[T](f: Context => Behavior[T]): Behavior[T] = new Behavior[T]:
    override def start(context: Context): Unit = f(context).start(context)
  def empty[T]: Behavior[T] = new Behavior[T] {}

abstract class AbstractBehavior[T](protected val context: Context) extends Behavior[T]:
  def onMessage(msg: T): Behavior[T]

class Probe[T]:
  var last: Option[T] = None
  def ref: Ref[T] = new Ref(this)

class Ref[-T](val probe: Probe[? >: T])

object Ref:
  implicit final class RefOps[-T](val ref: Ref[T]) extends AnyVal:
    def !(msg: T): Unit = ref.probe.asInstanceOf[Probe[T @scala.annotation.unchecked.uncheckedVariance]].last = Some(msg)

object Main:
  def spawn(b: Behavior[String]): Unit = b.start(new Context)

  def constructed(): Unit =
    val probe = new Probe[UnsupportedOperationException]
    spawn(Behavior.setup[String] { context =>
      context.spawn(
        Behavior.setup[String](_ =>
          new AbstractBehavior[String](context) {
            try {
              this.context.children
            } catch {
              case e: UnsupportedOperationException =>
                probe.ref ! e
            }
            override def onMessage(msg: String): Behavior[String] = this
          }))
      Behavior.empty
    })
    println(probe.last.map(_.getMessage))

  def in(test: => Any): Unit = test

  def main(args: Array[String]): Unit =
    constructed()
    in {
      val probe = new Probe[UnsupportedOperationException]
      spawn(Behavior.setup[String] { context =>
        new AbstractBehavior[String](context) {
          try {
            this.context.children
          } catch {
            case e: UnsupportedOperationException =>
              probe.ref ! e
          }
          override def onMessage(msg: String): Behavior[String] = this
        }
      })
      println(probe.last.map(_.getMessage))
    }
