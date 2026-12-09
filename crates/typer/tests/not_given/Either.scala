package ngl

import scala.annotation.implicitNotFound
import scala.util.{NotGiven, boundary}
import scala.util.boundary.Label

object either:
  private type NotNested = NotGiven[Label[Either[Nothing, Nothing]]]

  inline def apply[E, A](inline body: Label[Either[E, A]] ?=> A)(using
      @implicitNotFound("Nesting of either blocks is not allowed") nn: NotNested
  ): Either[E, A] = boundary(Right(body))
