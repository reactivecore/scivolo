import scala.collection.mutable

case class Req(n: Int)

object Split:
  val elided = mutable.Set.empty[Req]
  val kept = mutable.ListBuffer.empty[Req]
  def split(requests: Array[Req]): Unit =
    for (r <- requests)
      if (r.n == 2) elided += r
      else kept += r

  val ints: Set[Int] = Set(1)
  val list: List[Int] = List(1)
  def fixed(b: Boolean) = if b then ints else list
