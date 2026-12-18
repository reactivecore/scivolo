package app

import core.{CLength, Greeting}

object Main:
  def main(args: Array[String]): Unit =
    val greeting = Greeting.of("Scivolo")
    println(s"$greeting ${CLength.of(greeting)}")
