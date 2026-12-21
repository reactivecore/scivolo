package rm

object Use:
  def main(args: Array[String]): Unit =
    val l = List(1, 2)
    println((Mac.asSeq(1, 2), Mac.asSeq(), Mac.asSeq(1), Mac.asSeq(l*), Mac.asSeq(List(1, 2, 3)*)))
    println((Mac.notInline(1, 2), Mac.notInline(), Mac.notInline(1), Mac.notInline(l*)))
    println((Mac.asIterable(1, 2), Mac.asIterable(), Mac.asIterable(1), Mac.asIterable(l*)))
    println((Mac.passedOn(1, 2), Mac.passedOn(), Mac.passedOn(1), Mac.passedOn(l*)))
    println((Mac.generic(1, 2), Mac.generic[String](), Mac.generic("a"), Mac.generic(l*)))
    println((Mac.members(1, 2), Mac.members(), Mac.members(1), Mac.members(l*)))
    println((Mac.nested(1, 2), Mac.nested(), Mac.nested(l*)))
    println((Mac.kind(List(1, 2)*), Mac.kind(l*), Mac.kind(Vector(1)*), Mac.kind(1, 2), Mac.kind()))
    println((Mac.ascribed(1: Any), Mac.ascribed("a"), Mac.ascribed((2: Int): Any)))
