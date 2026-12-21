object Trees {
  case class Block(stats: List[Int], expr: Int)
}
import Trees.*
trait UntypedInfo {
  import untpd.*
  def last(t: Any): Int = t match {
    case Block(Nil, e) => e
    case _ => 0
  }
}
object untpd {
  type Block = Trees.Block
  def Block(stats: List[Int], expr: Int): Block = new Trees.Block(stats, expr)
  def Block(stat: Int, expr: Int): Block = Block(stat :: Nil, expr)
}
object laterextractoroverloads extends UntypedInfo {
  def main(args: Array[String]): Unit = println(last(untpd.Block(Nil, 3)) + last(untpd.Block(1, 4)))
}
