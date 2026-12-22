trait A { private type W = String; def a: Any = "a": W }
trait B { type W = Boolean }
trait C { this: A & B => def c: W = true }

trait D { private def log: Int = 1; def d = log }
trait E { private def log: String = "e"; def e = log }
object log { override def toString = "object log" }
trait F { this: D & E => def f = log }

class Service(val name: String)
class CrudService(name: String) extends Service(name + "!")
trait Named { self: CrudService => def x = self.name }

object Test {
  def main(args: Array[String]): Unit = {
    println((new C with A with B {}).c)
    println((new F with D with E {}).f)
    println((new CrudService("crud") with Named).x)
  }
}
