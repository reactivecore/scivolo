/** Type parameters bounded by one of an earlier clause that is settled first, as in ZIO (#1579). */
class Scope { def name = "scope" }
class Ann
class Live
class Clock
class Env[+R](val s: String) {
  def get[A >: R]: String = s
}
extension (e: Env[Scope]) def getScope: Scope = new Scope
class IOx[-R, +E, +A](val n: String) {
  def *>[R1 <: R, E1 >: E, B](that: IOx[R1, E1, B]): IOx[R1, E1, B] = new IOx(n + ">" + that.n)
  def as[B](b: B): IOx[R, E, B] = new IOx(n + ".as")
}
class Partial[R](val dummy: Boolean = true) {
  def apply[R1 <: R, E, A](f: Env[R] => IOx[R1, E, A]): IOx[R & R1, E, A] = { val x = f(new Env("env")); new IOx(x.n + "!") }
}
def environmentWith[R]: Partial[R] = new Partial[R]
def withClock(c: Clock): IOx[Scope, Nothing, Unit] = new IOx("clock")
def finalizer: IOx[Any, Nothing, Unit] = new IOx("fin")
class Layer[-R, +E, +A](val n: String)
class Scoped(val dummy: Boolean = true) {
  def apply[R, E, A](z: IOx[R, E, A]): Layer[R, E, A] = new Layer(z.n)
}
object Layer {
  def scoped[R, E, A](z: IOx[Scope & R, E, A]): Layer[R, E, A] = new Layer(z.n)
}
trait Tag[T] { def t: String }
object Tag { given Tag[Clock] = new Tag[Clock] { def t = "Clock" } }

def live: Layer[Ann & Live, Nothing, Clock] =
  Layer.scoped {
    environmentWith { env =>
      val scope = env.getScope
      val test = new Clock
      val u = env.get[Live] + env.get[Ann]
      withClock(test) *> finalizer.as(test)
    }
  }
def live2: Layer[Ann & Live, Nothing, Clock] = Layer.scoped(environmentWith(env => withClock(new Clock).as(new Clock)))
def bound[R, R1 <: R, A](e: Env[R] => R, f: IOx[R1, Nothing, A]): IOx[R & R1, Nothing, A] = new IOx("b" + f.n)
def live3: IOx[Ann & Scope, Nothing, Unit] = bound((e: Env[Ann & Scope]) => null, withClock(new Clock))

@main def earlierclausebounds(): Unit =
  println(live.n)
  println(live2.n)
  println(live3.n)
