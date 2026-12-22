// A trait's call of Object's protected clone: the VM runs it as Scala Native does; scivolo-jvm
// refuses it, as Scala 2.13 does.
trait Copies extends Cloneable { def copy(): Object = clone() }

class Sheep extends Copies

object traitclone {
  def main(args: Array[String]): Unit = {
    val sheep = new Sheep
    println(sheep.copy().getClass.getName + " " + (sheep.copy() ne sheep))
  }
}
