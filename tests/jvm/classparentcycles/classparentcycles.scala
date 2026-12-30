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

object classparentcycles {
  def main(args: Array[String]): Unit = {
    println(new Single {}.size + Single.size)
    println(Values.twice(Values.one).label + Values.all.head.count(Nil))
    val id: Members.v.Id = 3
    println(Members.v.next(id))
  }
}
