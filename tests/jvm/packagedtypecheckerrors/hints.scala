package scala.collection

object Hints:
  def run(): Unit =
    println(scala.compiletime.testing.typeCheckErrors("Sek"))
    println(scala.compiletime.testing.typeCheckErrors("Iterater"))
    println(scala.compiletime.testing.typeCheckErrors("zzmissing"))
