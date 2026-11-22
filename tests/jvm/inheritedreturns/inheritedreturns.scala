abstract class Mapper:
  def apply(x: Int): Int
  def name: String

class Lookup(from: List[Int], to: List[Int]) extends Mapper:
  override def apply(x: Int) =
    var fs = from
    var ts = to
    while fs.nonEmpty && ts.nonEmpty do
      if fs.head == x then return ts.head
      fs = fs.tail
      ts = ts.tail
    -x

  def name =
    if from.isEmpty then return "empty"
    s"lookup of ${from.size}"

@main def inheritedreturns =
  val m: Mapper = Lookup(List(1, 2, 3), List(10, 20, 30))
  println(m(2))
  println(m(5))
  println(m.name)
  println(Lookup(Nil, Nil).name)
