class GenericMap[Key, Value](keys: Array[Key], values: Array[Value]):
  private abstract class EntryIterator[T] extends Iterator[T]:
    def entry(idx: Int): T
    private var idx = 0
    def hasNext = idx < keys.length
    def next() =
      try entry(idx) finally idx += 1

  def iterator: Iterator[(Key, Value)] = new EntryIterator:
    def entry(idx: Int) = (keys(idx), values(idx))

abstract class Named[T] extends Ordering[T]:
  def name: String = "named"

@main def anonparentargs =
  println(GenericMap(Array("a", "b"), Array(1, 2)).iterator.toList)
  val o: Ordering[String] = new Named:
    def compare(x: String, y: String) = y.compareTo(x)
  println(List("a", "c", "b").sorted(using o))
