import lib.*

object libraryblocks {
  def main(args: Array[String]): Unit = {
    class Top
    object Top { given Tag[Top] = tag("user") }
    println(Blocks.alone(1))
    println(Blocks.withObject(2))
    println(Blocks.objectFirst)
    println(Blocks.nested({ class Top; Blocks.of[Top] }))
    println(Blocks.nested({ class Top; object Top { given Tag[Top] = tag("arg") }; Blocks.of[Top] + Blocks.withObject(3) }))
    println(Blocks.quoted({ class Top; object Top { given Tag[Top] = tag("spliced") }; Blocks.of[Top] }))
    println(Blocks.of[Top])
  }
}
