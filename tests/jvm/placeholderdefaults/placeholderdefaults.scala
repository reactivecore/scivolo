trait Async[F[_]]
given Async[List] = new Async[List] {}
class Request[F[_]](val name: String)

object Backend:
  def usingClient[F[_]: Async](
      client: String,
      customize: Request[F] => Request[F] = identity[Request[F]](_)
  ): String = client + ":" + customize(new Request[F]("r")).name

  def plain[F[_]](client: String, customize: Request[F] => Request[F] = identity[Request[F]](_)): String =
    client + ":" + customize(new Request[F]("p")).name

  def renamed[A](a: A, f: (A, Int) => String = (x: A, n: Int) => String.valueOf(x) * n): String = f(a, 2)

object placeholderdefaults:
  def main(args: Array[String]): Unit =
    println(Backend.usingClient[List]("c"))
    println(Backend.plain[Option]("o"))
    println(Backend.usingClient[List]("d", r => new Request[List](r.name + "!")))
    println(Backend.renamed("ab"))
