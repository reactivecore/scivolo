// Aliases and implicit members defined after the terms whose expected types name them.
import scala.language.implicitConversions

object Terms {
  given Int = 7
  val float = (1.5: L.F)
  val long = (10000000000: L.Lo)
  val function = (x => x + 1): L.Fun
  val context = (summon[Int] + 1: L.Con)
  val functions = List[L.Fun](x => x * 2, _ + 3)
  val sam = (x => x.toString): L.Sam
}

object Views extends Mid {
  val int: R = 1
  val string: R = "a"
  val double: R = 2.0
}

object laterexpectedtypes {
  def main(args: Array[String]): Unit = {
    println((Terms.float, Terms.long))
    println((Terms.function(1), Terms.context, Terms.functions.map(_(1)), Terms.sam.ap(3)))
    println((Views.int.name, Views.string.name, Views.double.name))
  }
}

trait Mid extends Low { implicit def view(x: L.S): R = new R("mid" + x) }
trait Low extends Lowest { implicit def view(x: L.I): R = new R("low" + x) }
trait Lowest { implicit def view(x: Double): R = new R("lowest" + x) }
class R(val name: String)
object L {
  type F = M.F; type Lo = Long; type S = String; type I = Int
  type Fun = M.Fun; type Con = Int ?=> Int; type Sam = M.Sam
}
object M { type F = Float; type Fun = Int => Int; trait Sam { def ap(x: Int): String } }
