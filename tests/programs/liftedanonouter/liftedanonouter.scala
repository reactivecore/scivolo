//> using scala 3.9.0
// An anonymous class in an anonymous class's method calling a local method that needs the trait's instance.
trait Emit { def apply(t: Int): Unit }
trait Stage { def run(e: Emit): Unit }
trait T {
  def last: Stage
  def decode: Stage = {
    enum State { case A, B }
    def pull(t: Int, o: Emit): State = { o(t); State.B }
    new Stage { def run(e: Emit): Unit = last.run(new Emit { def apply(t: Int): Unit = pull(t, e) }) }
  }
}
class C(val last: Stage) extends T

@main def liftedanonouter(): Unit =
  C(new Stage { def run(e: Emit) = { e(1); e(2) } }).decode.run(new Emit { def apply(t: Int) = println(t) })
