package r

import scala.collection.mutable.{ArrayBuffer => AB}
import scala.math.{Pi => P}

object Renamed:
  def run(): Unit =
    println(scala.compiletime.testing.typeCheckErrors("ABB"))
    println(scala.compiletime.testing.typeCheckErrors("val x: P = 1"))
    println(scala.compiletime.testing.typeCheckErrors("ArrayBufer"))
