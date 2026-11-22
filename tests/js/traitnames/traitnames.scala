trait Ops:
  val ++ : Int = 1
  val plain: Int = 2
class OpsImpl extends Ops

trait Hidden:
  private val secret: Int = 1
  private var count: Int = 0
  class In:
    def get: Int =
      count += 1
      secret + count
class HiddenImpl extends Hidden

object Traitnames:
  def main(args: Array[String]): Unit =
    val o = OpsImpl()
    println(o.++ + o.plain)
    val h = HiddenImpl()
    println(h.In().get)
