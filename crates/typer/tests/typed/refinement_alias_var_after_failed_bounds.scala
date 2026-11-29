trait Ctx[F[_]]
trait Mon[F[_]]:
  type Context <: Ctx[F]

class Wrap[F[_], C <: Ctx[F]](using val am: Mon[F] { type Context = C })

object Test:
  def wrap[C](m: Mon[List] { type Context = C }): C = ???
  def doIt[F[_]](using am: Mon[F]) = new Wrap(using am)
  def ctx(m: Mon[List]) = wrap(m)
