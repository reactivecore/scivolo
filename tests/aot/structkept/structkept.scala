import scala.scalanative.unsafe.*

/** Arrays of the heap that only `CStruct`s and `CArray`s made from pointers into them still use. */
object structkept {
  type Node = CStruct2[Int, Ptr[Byte]]
  type Four = CArray[Int, Nat._4]

  def main(args: Array[String]): Unit = {
    val structs = new Array[Node](100)
    val arrays = new Array[Four](100)
    fill(structs, arrays)
    collect()
    println(s"structs: ${structs.map(_._1).sum}")
    println(s"C arrays: ${arrays.map(a => a(2)).sum}")
  }

  @noinline def fill(structs: Array[Node], arrays: Array[Four]): Unit = {
    var i = 0
    while (i < 100) {
      val node = new Array[Byte](1024).at(0).asInstanceOf[Ptr[Node]]
      node._1 = i + 1
      structs(i) = !node
      val four = new Array[Byte](1024).at(0).asInstanceOf[Ptr[Four]]
      (!four)(2) = i + 1
      arrays(i) = !four
      i += 1
    }
  }

  /** Collects, then overwrites the memory that became free. */
  @noinline def collect(): Int = {
    System.gc()
    var sum = 0
    var i = 0
    while (i < 20000) {
      val numbers = new Array[Int](256)
      java.util.Arrays.fill(numbers, -7)
      sum += numbers(i & 255)
      i += 1
    }
    sum
  }
}
