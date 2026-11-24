trait Fn:
  type F[_]
  def make: F[Int]

case class Bar[G[_]](label: String)

def bar(using fn: Fn): Bar[fn.F] = Bar[fn.F]("bar")

def wrap[A](a: A): List[A] = List(a)

given Fn with
  type F[X] = Option[X]
  def make = Some(1)

@main def Test: Unit =
  val bs = wrap(bar)
  println(bs.map(_.label))
