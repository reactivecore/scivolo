//> using scala 3.9.0

trait CB[X] { def get: X }

trait WrapperConvert[F[_], G[_]]:
  def conv[X](fx: F[X]): G[X]

object WrapperConvert:
  implicit def id[F[_]]: WrapperConvert[F, F] = new WrapperConvert[F, F]:
    def conv[X](fx: F[X]): F[X] = fx

transparent inline given convertX: [F[_], X] => (wc: WrapperConvert[F, CB]) => Conversion[F[X], X] =
  new Conversion[F[X], X]:
    def apply(fx: F[X]) = wc.conv(fx).get

trait Fn:
  type F[_]
  def make: F[Int]

case class Bar[G[_]](label: String)

def bar(using fn: Fn): Bar[fn.F] = Bar[fn.F]("bar")

def wrap[A](a: A): List[A] = List(a)

given Fn with
  type F[X] = Option[X]
  def make = Some(1)

@main def hkordering(): Unit =
  val cb = new CB[Int] { def get = 41 }
  println(summon[Conversion[CB[Int], Int]](cb) + 1)
  println(wrap(bar).map(_.label))
  println(summon[Fn].make)
