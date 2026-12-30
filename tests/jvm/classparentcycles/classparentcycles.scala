trait Single extends Family[Single.type]
object Single extends Single
abstract class Family[X] { def size = 1 }

object Values {
  val one: Item = new Item
  val all: List[Item] = List(one)
  def twice(item: Item): Item = item
}
class Item extends Tagged[Values.one.type] with Listed[Values.all.type] { def label = "item" }
class Tagged[A]
trait Listed[A] { def count(as: List[A]): Int = as.size }

object Members { val v: Owner = new Owner }
class Owner extends Tagged[Members.v.type] { type Id = Int; def next(id: Id): Int = id + 1 }

object First extends First
class Numbered[A] { def id = 40 }
trait First extends Numbered[Second.type]
class User extends Second { def twice = id * 2 }
object Second extends Second
trait Second extends First

trait Shape extends Entity[Shapes.unit.type] { def area: Int }
trait Square extends Shape { def side: Int; def area = side * side }
object Shapes { val unit: Square = new Square { def side = 1 } }
abstract class Entity[A] { def id = 40 }

object classparentcycles {
  def main(args: Array[String]): Unit = {
    println(new Single {}.size + Single.size)
    println(Values.twice(Values.one).label + Values.all.head.count(Nil))
    val id: Members.v.Id = 3
    println(Members.v.next(id))
    println(new User().twice)
    (new Second {}: Any) match { case n: Numbered[?] => println("numbered"); case _ => println("other") }
    println(Second.getClass.getSuperclass.getSimpleName)
    val square: Square = new Square { def side = 3 }
    println(square.id + square.area)
  }
}
