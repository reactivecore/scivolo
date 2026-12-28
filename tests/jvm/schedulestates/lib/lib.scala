trait Zippable[-A, -B] { type Out; def zip(a: A, b: B): Out }
object Zippable {
  type Out[-A, -B, C] = Zippable[A, B] { type Out = C }
  implicit def pair[A, B]: Zippable.Out[A, B, (A, B)] =
    new Zippable[A, B] { type Out = (A, B); def zip(a: A, b: B) = (a, b) }
}
trait Schedule[-Env, -In, +Out] { self =>
  type State
  def out: Out
  def &&[Env1 <: Env, In1 <: In, Out2](that: Schedule[Env1, In1, Out2])(implicit
    zippable: Zippable[Out, Out2]
  ): Schedule.WithState[(self.State, that.State), Env1, In1, zippable.Out] =
    new Schedule[Env1, In1, zippable.Out] {
      type State = (self.State, that.State)
      def out = zippable.zip(self.out, that.out)
    }
  def map[Out2](f: Out => Out2): Schedule.WithState[self.State, Env, In, Out2] =
    new Schedule[Env, In, Out2] { type State = self.State; def out = f(self.out) }
  def *>[Env1 <: Env, In1 <: In, Out2](
    that: Schedule[Env1, In1, Out2]
  )(implicit t: DummyImplicit): Schedule.WithState[(self.State, that.State), Env1, In1, Out2] =
    (self && that).map(_._2)
}
object Schedule {
  type WithState[S, -Env, -In, +Out] = Schedule[Env, In, Out] { type State = S }
  val forever: WithState[Long, Any, Any, Long] = new Schedule[Any, Any, Long] { type State = Long; def out = 1L }
  def recurs(n: Int): WithState[Long, Any, Any, Long] =
    new Schedule[Any, Any, Long] { type State = Long; def out = n.toLong }
}
class Stream[-R, +E, +A](val a: A)
object Stream {
  def from[R, A](s: => Schedule[R, Any, A])(implicit t: DummyImplicit): Stream[R, Nothing, A] = new Stream(s.out)
}
