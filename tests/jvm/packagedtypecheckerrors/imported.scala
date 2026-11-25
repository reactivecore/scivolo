package q

import scala.compiletime.testing.typeCheckErrors

object Imported:
  def run(): Unit =
    println(typeCheckErrors("missing"))