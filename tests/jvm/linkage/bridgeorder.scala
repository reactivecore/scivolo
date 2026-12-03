package bridgeorder

trait Fragable[A]:
  def frags(a: A): List[String]

class ListFragable extends Fragable[List[Int]]:
  def frags(xs: List[Int]): List[String] = xs.flatMap(x => List(x.toString))
