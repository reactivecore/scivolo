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

class Node(val subs: IArray[Node.Sub])
object Node:
  class Sub
