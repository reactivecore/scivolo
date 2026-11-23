type Refs[X] = X match
  case Int => String
  case _ => List[Int]

object Test:
  val x: String = "x"
  final val c = 4

  def ints[T <: 3 | 4](ts: Array[T]): Int = ts.length
  def strs[T <: "a" | "b"](ts: Array[T]): Int = ts.length
  def paths[T <: x.type](ts: Array[T]): Int = ts.length
  def consts[T <: c.type](ts: Array[T]): Int = ts.length
  def refs[X](xs: Array[Refs[X]]): Int = xs.length

  def run(): Unit =
    println(ints(Array[3 | 4](3, 4)))
    println(strs(Array["a" | "b"]("a", "b", "a")))
    println(paths(Array[x.type](x)))
    println(consts(Array[c.type](c)))
    println(refs[Int](Array("a", "b")))
    println(List[3](3, 3).sum)
    println(List["s"]("s").head)

@main def singletonarrays(): Unit = Test.run()
