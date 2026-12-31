import scala.compiletime.testing.typeChecks

def wrapped(t: Wrapped[List]): t.Y[Int] = List(1)

def both(x: Listed & Each): Seq[Int] = x.all(3)

type PolyBox = Box { def poly[A](x: A): Int }

@main def librarygivens(): Unit =
  println(wrapped(new Wrapped[List] {}))
  println((new IntBox).asInstanceOf[PolyBox].poly("a") + 1)
  println(both(Twice()))
  println(path(Leaf()))

  def r: IntFun.R = IntFun.to(1)
  val joined = run(fun((x: Int) => pick(run(const(r), 2), run(const(r), 2))), 2)
  println(named(joined))

  println(typeChecks("1: Age"))
