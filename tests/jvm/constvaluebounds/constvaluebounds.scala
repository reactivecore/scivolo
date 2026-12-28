import scala.compiletime.{constValue, constValueOpt}
import scala.compiletime.testing.typeChecks
object constvaluebounds {
  type One = 1 | 1
  type Mixed = 1 | 2
  type Low <: 11
  trait Marked
  type Both = Marked & 5
  type Deep = (1 | 1) & Any
  type Chain <: Low
  inline def of[A <: 3]: Int = constValue[A]
  def main(args: Array[String]): Unit = {
    println(constValue[One])
    println(constValue[Low])
    println(constValue[Both])
    println(constValue[Deep])
    println(constValue[Chain])
    println(typeChecks("constValue[One]"))
    println(typeChecks("constValue[Low]"))
    println(typeChecks("constValue[Both]"))
    println(typeChecks("constValue[Mixed]"))
    println(of[3])
    println(constValueOpt[One])
    println(constValueOpt[Low])
    println(typeChecks("def f[A <: 3] = constValue[A]"))
  }
}
