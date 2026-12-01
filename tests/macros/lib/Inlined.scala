package macrolib

/** Inline methods whose bodies a caller reads from TASTy. */
trait Writers:
  trait ObjectWriter[T]:
    def length(v: T): Int
    def writeToObject[R](ctx: List[R], v: T): String

  trait CaseClassWriter[V] extends ObjectWriter[V]:
    def run(v: V): String = writeToObject(Nil, v)

object Inlined extends Writers:
  inline def writer[T]: CaseClassWriter[T] = new CaseClassWriter[T]:
    def length(v: T): Int = 1
    def writeToObject[R](ctx: List[R], v: T): String = "wrote " + v

  inline def projection(w: Any): Int = w.asInstanceOf[Writers#ObjectWriter[Int]].length(1)

  inline def iarray: Int = new Node(IArray(new Node.Sub)).subs.length

  inline def named: String = new Leaf().variance("a")

  inline def wildcard(leaves: Iterator[? <: Leaf]): Int = leaves.flatMap(_.parts).toSet.size

  inline def heads[T <: Tuple, U <: Tuple]: String = inline scala.compiletime.erasedValue[(T, U)] match
    case _: (h1 *: t1, h2 *: t2) => "two heads"
    case _ => "none"

class Leaf:
  def variance(flags: Int): String = "flags"
  @scala.annotation.targetName("varianceOfName") def variance(name: String): String = "name"
  final def parts: Set[String] = Set("a", "b")

class Node(val subs: IArray[Node.Sub])
object Node:
  class Sub
