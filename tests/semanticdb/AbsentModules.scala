package sdbabsent:
  import scala.annotation.StaticAnnotation

  trait Local
  class Name(name: String) extends StaticAnnotation

package sdbabsentuse:
  import scala.collection.{BitSet, IterableOnceOps, StrictOptimizedSeqOps}
  import scala.collection.immutable.ListSet
  import sdbabsent.{Local, Name}

  object Use:
    def bits: BitSet = BitSet(1)
    def set: ListSet[Int] = ListSet(1)
    def ops: Option[StrictOptimizedSeqOps[Int, List, List[Int]]] = None
    def once: Option[IterableOnceOps[Int, List, List[Int]]] = None
    def local: Option[Local] = None
    def name: Name = Name("n")
