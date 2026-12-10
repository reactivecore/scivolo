// `summonFrom` evidence leaves the type variables of the enclosing call open: each `ok()` adds a
// lower bound to `E`, which becomes `String | Int`; `A` is inferred from the body.
import scala.compiletime.{error, summonFrom}

final class Label[-T]:
  def fail(t: T): Nothing = throw new RuntimeException(t.toString)

object either:
  inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A): Either[E, A] = Right(body(using new Label))

  extension [E, A](inline t: Either[E, A])
    transparent inline def ok(): A =
      summonFrom {
        case given Label[Either[E, Nothing]] =>
          if t.isLeft then summon[Label[Either[E, Nothing]]].fail(Left(t.swap.toOption.get)) else t.toOption.get
        case _ => error("`.ok()` can only be used within an `either` call.")
      }

  extension [E, A](inline t: Either[E, A])
    transparent inline def get(): A =
      val label: Label[Either[E, Nothing]] = scala.compiletime.summonInline[Label[Either[E, Nothing]]]
      if t.isLeft then label.fail(Left(t.swap.toOption.get)) else t.toOption.get

import either.{get, ok}

object Test:
  val fail1: Either[Int, String] = Left(1)
  val fail3: Either[String, String] = Left("x")
  val good: Either[String, Int] = Right(3)

  val one = either(good.ok() + 1)
  val both = either((fail3.ok(), fail1.ok()))
  val expected: Either[Int | String, (String, String)] = either((fail3.ok(), fail1.ok()))
  val inlineSummoned: Either[Int | String, (String, String)] = either((fail3.get(), fail1.get()))
