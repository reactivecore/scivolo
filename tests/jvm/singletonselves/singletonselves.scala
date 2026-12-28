trait Named { this: Singleton => def name: String }
trait Sub extends Named { this: Singleton => }
abstract class Prefixed(val prefix: String) { this: Singleton => def full: String = prefix + toString }

object Top extends Named { def name = "Top" }
case object Case extends Prefixed("a ")
class Outer { object Inner extends Sub { def name = "Inner" } }

object singletonselves {
  object Member extends Prefixed("a ") with Named { def name = "Member"; override def toString = name }
  def main(args: Array[String]): Unit = {
    object Local extends Sub { def name = "Local" }
    println(List[Named](Top, new Outer().Inner, Member, Local).map(_.name))
    println(Case.full + Member.full)
  }
}
