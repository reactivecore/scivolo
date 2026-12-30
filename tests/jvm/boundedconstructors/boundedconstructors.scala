/** Calls whose type constructor parameters bound each other from below, as in fs2 (#1579). */
type Pure[A] <: Nothing
class IO[+A](val a: A) { def >>[B](o: IO[B]): IO[B] = o; def *>[B](o: IO[B]): IO[B] = o }
object IO { def apply[A](a: => A): IO[A] = new IO(a); given Conc[IO] = new Conc[IO] { def n = "IO" } }
trait Appl[F[_]] { def n: String }
trait Conc[F[_]] extends Appl[F]
class Sem[F[_]] { def release: F[Unit] = null.asInstanceOf[F[Unit]] }
class Stream[+F[_], +O] {
  def onFinalize[F2[x] >: F[x]](f: F2[Unit])(implicit F2: Appl[F2]): Stream[F2, O] = { println("fin " + F2.n); new Stream }
  def interruptWhen[F2[x] >: F[x]: Conc](h: Sem[F2]): Stream[F2, O] = { println("int " + summon[Conc[F2]].n); new Stream }
  def switchMap[F2[x] >: F[x], O2](f: O => Stream[F2, O2])(implicit F: Conc[F2]): Stream[F2, O2] = { println("sw " + F.n); f(null.asInstanceOf[O]); new Stream }
  def concurrently[F2[x] >: F[x], O2](t: Stream[F2, O2])(implicit F: Conc[F2]): Stream[F2, O] = { println("con " + F.n); new Stream }
  def evalMap[F2[x] >: F[x], O2](f: O => F2[O2]): Stream[F2, O2] = new Stream
  def spawning[F2[x] >: F[x]]: Sp[F2, O] = new Sp
}
class Sp[F2[_], +O] { def apply(bg: Stream[F2, Any])(implicit F: Conc[F2]): Stream[F2, O] = new Stream }
object Stream {
  def emit[F[x] >: Pure[x], O](o: O): Stream[F, O] = new Stream
  def range[F[x] >: Pure[x]](a: Int, b: Int): Stream[F, Int] = new Stream
  def repeatEval[F[_], O](f: F[O]): Stream[F, O] = new Stream
  def eval[F[_], O](f: F[O]): Stream[F, O] = new Stream
}
@main def boundedconstructors(): Unit = {
  val sem = new Sem[IO]
  val s: Stream[Pure, Int] = Stream.emit(1)
  val si: Stream[IO, Int] = Stream.emit(1)
  Stream.repeatEval(IO(1) *> IO(2)).onFinalize(sem.release)
  si.concurrently(si).onFinalize(sem.release)
  si.spawning[IO](si).onFinalize(sem.release)
  s.evalMap(_ => sem.release).interruptWhen(sem)
  s.switchMap(x => Stream.emit(x).onFinalize(sem.release))
  Stream.range(0, 2).switchMap(x => Stream.emit(x).onFinalize(sem.release))
  s.concurrently(si)
  si.concurrently(Stream.emit(1))
  s.concurrently(s.evalMap(_ => sem.release))
  si.switchMap(_ => Stream.repeatEval(IO(1)).onFinalize(sem.release))
  Stream.eval(IO(1)).switchMap(_ => Stream.repeatEval(IO(1)).onFinalize(sem.release)).concurrently(s)
}
