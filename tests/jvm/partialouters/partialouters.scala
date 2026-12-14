// Partial functions in the body of an anonymous class passed by name inside a class body, whose
// patterns select members of the anonymous class, as in Pekko's `TestFSMRefSpec`.
object FSM:
  case class Event[D](event: Any, data: D)
  object StateTimeout

trait FSM[S, D]:
  type Event = FSM.Event[D]
  type StateFunction = PartialFunction[Event, S]
  val Event: FSM.Event.type = FSM.Event
  val StateTimeout: FSM.StateTimeout.type = FSM.StateTimeout
  private var handlers = Map.empty[S, StateFunction]
  private var state: Option[(S, D)] = None
  final def startWith(s: S, d: D): Unit = state = Some((s, d))
  final def when(s: S, timeout: Int = 0)(f: StateFunction): Unit = handlers += s -> f
  def goto(s: S): S = s
  def send(event: Any): String =
    val (s, d) = state.get
    val e = FSM.Event(event, d)
    handlers(s).lift(e).map(to => { state = Some((to, d)); s"$s -> $to" }).getOrElse("unhandled")

trait Actor

object TestRef:
  def apply[S, D, T <: Actor](factory: => T, name: String)(implicit ev: T <:< FSM[S, D]): FSM[S, D] =
    ev(factory)

class Spec:
  extension (s: String) def must(f: => Unit): Unit = f
  def check(s: String): Unit = println(s)

class FSMSpec extends Spec:
  "a machine" must {
    "go" must {
      val fsm = TestRef(new Actor with FSM[Int, String] {
          startWith(1, "")
          when(1) {
            case Event("go", _)         => goto(2)
            case Event(StateTimeout, _) => goto(3)
          }
          when(2) {
            case Event("back", _) => goto(1)
          }
        }, "one")
      check(fsm.send("go"))
      check(fsm.send("go"))
      check(fsm.send("back"))
      check(fsm.send(FSM.StateTimeout))
    }
  }

object Main:
  def main(args: Array[String]): Unit =
    new FSMSpec
