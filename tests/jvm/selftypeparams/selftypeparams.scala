trait Poll[F[_]] {
  def apply[A](fa: F[A]): F[A]
}

trait Cancel[F[_], E] {
  implicit private def F: Cancel[F, E] = this
  def name: String = F.getClass.getName.takeWhile(_ != '.')
  def uncancelable[A](body: Poll[F] => F[A]): F[A]
}

object Cancel {
  trait Uncancelable[F[_], E] { this: Cancel[F, E] =>
    private val IdPoll = new Poll[F] {
      def apply[A](fa: F[A]) = fa
    }
    def uncancelable[A](body: Poll[F] => F[A]): F[A] = body(IdPoll)
  }
}

object Options extends Cancel[Option, String] with Cancel.Uncancelable[Option, String]

trait Async[F[_]] { def delay[A](a: => A): F[A] }

trait Deprecated[F[_]] { self: Files[F] =>
  protected implicit val F: Async[F]
  def exists(name: String): F[Boolean] = F.delay(name.nonEmpty)
}

trait Files[F[_]] extends Deprecated[F]

object OptionFiles extends Files[Option] {
  protected implicit val F: Async[Option] = new Async[Option] { def delay[A](a: => A) = Some(a) }
}

@main def Test(): Unit =
  println(Options.uncancelable(poll => poll(Some(3))))
  println(OptionFiles.exists("a"))
