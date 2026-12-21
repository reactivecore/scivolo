trait Par[M[_]] { type F[_] }
object Par { type Aux[M[_], F0[_]] = Par[M] { type F[x] = F0[x] } }

case class Valid[A](a: A)
case class Wrap[M[_], A](value: M[Option[A]])

trait Arb[T] { def gen: T }
object Arb {
  given Arb[Int] = new Arb[Int] { def gen = 42 }
  given [A](using a: Arb[A]): Arb[Option[A]] = new Arb[Option[A]] { def gen = Some(a.gen) }
  given [A](using a: Arb[A]): Arb[Valid[A]] = new Arb[Valid[A]] { def gen = Valid(a.gen) }
  given [M[_], A](using a: Arb[M[Option[A]]]): Arb[Wrap[M, A]] = new Arb[Wrap[M, A]] { def gen = Wrap(a.gen) }
}

object Test {
  given parEither[E]: Par.Aux[[x] =>> Either[E, x], [x] =>> Valid[x]] =
    new Par[[x] =>> Either[E, x]] { type F[x] = Valid[x] }

  given parWrap[M[_]](using P: Par[M]): Par.Aux[[x] =>> Wrap[M, x], [x] =>> Wrap[P.F, x]] =
    new Par[[x] =>> Wrap[M, x]] { type F[x] = Wrap[P.F, x] }

  def gen[M[_]](using ev: Par[M]): Arb[ev.F[Int]] ?=> ev.F[Int] = summon[Arb[ev.F[Int]]].gen

  def main(args: Array[String]): Unit = {
    val p = parWrap[[x] =>> Either[String, x]](using parEither[String])
    val typed: p.F[Int] = Wrap(Valid(Some(1)))
    val wrapped: Wrap[[x] =>> Valid[x], Int] = typed
    println(wrapped)

    val generated = gen[[x] =>> Wrap[[y] =>> Either[String, y], x]]
    println(generated)
    generated.value match {
      case Valid(o: Option[?]) => println(s"an option: $o")
    }

    val twice = gen[[x] =>> Wrap[[z] =>> Wrap[[y] =>> Either[String, y], z], x]]
    println(twice)
    twice.value.value match {
      case Valid(Some(Some(i: Int))) => println(i + 1)
    }
  }
}
