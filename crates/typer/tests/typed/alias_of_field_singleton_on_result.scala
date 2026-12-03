class Box[A](val x: A):
  type T = x.type
  type L = List[x.type]
  def get: T = x
  def all: L = List(x)
object Test:
  def mk(): Box[String] = Box("a")
  val s: String = mk().get
  val l: List[String] = mk().all
  def main(args: Array[String]): Unit = println(s + l)
