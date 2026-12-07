import scala.reflect.Selectable.reflectiveSelectable

class Base
object Base { extension (c: Base) def show: String = "base" }
class Code extends Base
class Holder { val code: Code = new Code }
object Holder {
  extension (c: Code) def show: String = "holder"
  given Show[Units.type] = new Show[Units.type] { def show = "holder" }
}

trait Show[-A] { def show: String }
object Units extends Base { given Show[Base] = new Show[Base] { def show = "units" } }

object memberscope {
  def member(r: Holder): String = r.code.show
  def structural(r: Holder { def code: Code }): String = r.code.show
  def singleton(r: Holder { def single: Units.type }): String = summon[Show[r.single.type]].show
  def main(args: Array[String]): Unit = {
    println(member(new Holder))
    println(structural(new Holder))
    println(singleton(new Holder { def single: Units.type = Units }))
  }
}
