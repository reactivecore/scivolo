import scala.util.boundary
import scala.util.boundary.{Label, break}

trait Support[-T] {
  type Success
  type Failure
  def decode[X <: T](value: X): Either[Failure, Success]
}

object Support {
  type Aux[T, F, S] = Support[T] { type Failure = F; type Success = S }
}

object q {
  inline def quest[T](f: Label[T] ?=> T): T = boundary { f }

  extension [T](in: T) {
    inline def ?[F, S](using support: Support.Aux[T, F, S], label: Label[F]): S =
      support.decode(in) match {
        case Left(bad: F) => break(bad)
        case Right(ok)    => ok
      }
  }
}

import q.*

sealed trait Result[+T]

object Result {
  case class Ok[T](value: T)         extends Result[T]
  case class Failed(message: String) extends Result[Nothing]
}

given resultSupport[T]: Support[Result[T]] with {
  override type Success = T
  override type Failure = Result.Failed
  override def decode[X <: Result[T]](value: X): Either[Result.Failed, T] = value match {
    case Result.Ok(v)     => Right(v)
    case f: Result.Failed => Left(f)
  }
}

class Service {
  def validate(name: String): Result[Unit] =
    if (name.isEmpty) Result.Failed("empty") else Result.Ok(())

  def create(name: String): Result[String] = quest {
    validate(name).?
    Result.Ok(name)
  }
}

@main def givenclassmembers(): Unit = {
  println(Service().create("a"))
  println(Service().create(""))
}
