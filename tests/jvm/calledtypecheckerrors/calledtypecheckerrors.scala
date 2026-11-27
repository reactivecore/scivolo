package p

import scala.compiletime.testing.typeCheckErrors

object Test:
  def main(args: Array[String]): Unit =
    println(typeCheckErrors("Optin(1)"))
    println(typeCheckErrors("zork(1)"))
    println(typeCheckErrors("zork[Int](1)"))
