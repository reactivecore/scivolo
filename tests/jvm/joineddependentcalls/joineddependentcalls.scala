/** Joins of calls whose type arguments are type members of each other's arguments. */
import scala.compiletime.testing.typeChecks

object Contravariant {
  class Env
  class Con[-R]
  trait Mod { type R }
  def mod[R0](r: Con[R0]): Mod { type R = R0 } = new Mod { type R = R0 }
  def con(m: Mod): Con[m.R] = new Con
  def join[R](x: Con[R], y: Con[R]): Con[R] = x
  def env: Con[Env] = new Con
  trait Show[-A] { def s: String }
  trait Low { given low: [A] => Show[A] = new Show[A] { def s = "other" } }
  object Show extends Low { given envs: Show[Con[Env]] = new Show[Con[Env]] { def s = "Con[Env]" } }
  def show[A](a: A)(using s: Show[A]): String = s.s
  def run(): Unit =
    val h = join(con(mod(env)), con(mod(env)))
    println(show(h))
    println(typeChecks("val r: Con[Env] = h"))
}

object Zipped {
  class Fun[-R, +A] {
    def zip[R1 <: R, B](o: Fun[R1, B]): Fun[R1, (A, B)] = new Fun
    def get: Option[A] = None
    def fm[R1 <: R, B](f: A => Fun[R1, B]): Fun[R1, B] = new Fun
    def or[R1 <: R, A1 >: A](o: Fun[R1, A1]): Fun[R1, A1] = new Fun
  }
  def env[R]: Fun[R, R] = new Fun
  trait Show[A] { def s: String }
  trait Low { given low: [A] => Show[A] = new Show[A] { def s = "other" } }
  object Show extends Low {
    given none: Show[Option[(Nothing, Nothing)]] = new Show[Option[(Nothing, Nothing)]] { def s = "Nothing" }
    given any: Show[Option[(Any, Any)]] = new Show[Option[(Any, Any)]] { def s = "Any" }
  }
  def show[A](a: A)(using s: Show[A]): String = s.s

  class S { type St }
  class V[T](val v: T) extends S { type St = T }
  class Env
  class Cn[-T]
  def qn(s: S): Cn[s.St] = new Cn
  def srv[A](c: Cn[A]): Fun[A, A] = new Fun
  def succ[A](a: A): Fun[Any, A] = new Fun
  class Co[+T]
  def acc[R, A](a: Co[A]): Fun[R, A] = new Fun
  trait Of[A] { def s: String }
  trait Other { given low: [A] => Of[A] = new Of[A] { def s = "other" } }
  object Of extends Other {
    given none: Of[Nothing] = new Of[Nothing] { def s = "Nothing" }
    given int: Of[Int] = new Of[Int] { def s = "Int" }
    given any: Of[Any] = new Of[Any] { def s = "Any" }
  }
  def both[A](x: Fun[Nothing, A], y: Fun[Nothing, A])(using o: Of[A]): String = o.s

  def run(): Unit =
    val a = env.zip(env)
    val g = a.get
    println(show(g))
    println(typeChecks("val r: Option[(String, String)] = g"))
    val chained = succ("a").zip(srv(qn(V(1)))).zip(succ("b"))
    println(chained.get)
    println(typeChecks("val r: Fun[Int, ((String, Int), String)] = chained"))
    println(both(srv(new Cn[Int]).or(srv(new Cn[Int])), srv(new Cn[Int])))
    println(both(env, srv(new Cn[String]).or(srv(new Cn[String]))))
    val nested = env.fm(x => env.or(srv(new Cn[Env])).or(acc(new Co[Env])))
    println(show(nested.get))
    println(typeChecks("both(srv(new Cn[String]).or(env), env)"))
    println(typeChecks("val r: Fun[Any, ((String, Int), String)] = chained"))
}

@main def joineddependentcalls(): Unit =
  Contravariant.run()
  Zipped.run()
