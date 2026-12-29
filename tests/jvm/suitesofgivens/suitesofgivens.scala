/** Arguments of a repeated parameter whose types are members of givens that take the environment of
  * another given, as the tests of a suite in ZIO (#1579). */
class Result
class Eff[-R, +E, +A](val n: String)
class Gen[-R, +A](val a: A)
class Spec[-R, +E](val n: String)

trait Check[R, In] { type OutEnv <: R; type OutErr; def apply(in: => In): Eff[OutEnv, OutErr, Result] }
object Check extends CheckLow {
  type WithOut[R, In, R0, E0] = Check[R, In] { type OutEnv = R0; type OutErr = E0 }
  implicit def plain[R, A <: Result]: WithOut[R, A, R, Nothing] =
    new Check[R, A] { type OutEnv = R; type OutErr = Nothing; def apply(in: => A) = new Eff("plain") }
}
trait CheckLow {
  implicit def eff[R, R1, E, A <: Result]: Check.WithOut[R, Eff[R1, E, A], R & R1, E] =
    new Check[R, Eff[R1, E, A]] { type OutEnv = R & R1; type OutErr = E; def apply(in: => Eff[R1, E, A]) = in }
}

trait Test[-R, In] { type Out; def apply(l: String, in: => In): Out }
object Test extends TestLow {
  type WithOut[R, In, O] = Test[R, In] { type Out = O }
  implicit def plain[A <: Result]: WithOut[Any, A, Spec[Any, Nothing]] =
    new Test[Any, A] { type Out = Spec[Any, Nothing]; def apply(l: String, in: => A) = new Spec(l) }
}
trait TestLow {
  implicit def eff[R, E, A <: Result]: Test.WithOut[R, Eff[R, E, A], Spec[R, E]] =
    new Test[R, Eff[R, E, A]] { type Out = Spec[R, E]; def apply(l: String, in: => Eff[R, E, A]) = new Spec(l + in.n) }
}

trait Suite[In] { type OutEnv; type OutErr; def apply(in: Seq[In]): Spec[OutEnv, OutErr] }
object Suite extends SuiteLow {
  type WithOut[In, R0, E0] = Suite[In] { type OutEnv = R0; type OutErr = E0 }
  implicit val none: WithOut[Nothing, Any, Nothing] =
    new Suite[Nothing] { type OutEnv = Any; type OutErr = Nothing; def apply(in: Seq[Nothing]) = new Spec("none") }
}
trait SuiteLow {
  implicit def spec[R, E]: Suite.WithOut[Spec[R, E], R, E] =
    new Suite[Spec[R, E]] { type OutEnv = R; type OutErr = E; def apply(in: Seq[Spec[R, E]]) = new Spec(in.map(_.n).mkString("(", ",", ")")) }
}

def check[R <: Any, A, B, In](g: Gen[R, A], h: Gen[R, B])(f: (A, B) => In)(implicit c: Check[R, In]): Eff[c.OutEnv, c.OutErr, Result] = c(f(g.a, h.a))
def test[In](l: String)(in: => In)(implicit t: Test[Nothing, In]): t.Out = t(l, in)
def suite[In](l: String)(specs: In*)(implicit s: Suite[In]): Spec[s.OutEnv, s.OutErr] = s(specs)
def ints: Gen[Any, Int] = new Gen(1)
def result(b: Boolean): Result = new Result

class Env
class Specs {
  val expected: Spec[Env, Any] = suite("all")(
    suite("inner")(
      test("a") { check(ints, ints) { (a, b) => result(a == b) } },
      test("b") { check(ints, ints) { (a, b) => new Eff[Any, Nothing, Result]("eff" + a + b) } }
    )
  )
  val any = suite("inner")(
    test("a") { check(ints, ints) { (a, b) => result(a == b) } },
    test("b") { check(ints, ints) { (a, b) => new Eff[Any, Nothing, Result]("eff" + a + b) } }
  )
  val env = suite("one")(
    test("c")(check(ints, ints)((a, b) => new Eff[Env, String, Result]("c"))),
    test("d")(result(true)),
    test("e")(check(ints, ints)((a, b) => result(true)))
  )
}
@main def suitesofgivens(): Unit = {
  val s = new Specs
  println(s.expected.n)
  println(s.any.n)
  println(s.env.n)
  for (m <- List("expected", "any", "env")) println(classOf[Specs].getMethod(m).getGenericReturnType)
}
