import scala.annotation.unchecked.uncheckedVariance
import scala.compiletime.uninitialized

abstract class Tree[+T]:
  protected var myTpe: T @uncheckedVariance = uninitialized
  def withType(t: T @uncheckedVariance): this.type =
    myTpe = t
    this
  def tpe: T @uncheckedVariance = myTpe

class Leaf extends Tree[String]

object Test:
  def main(args: Array[String]): Unit = println(Leaf().withType("x").tpe)
