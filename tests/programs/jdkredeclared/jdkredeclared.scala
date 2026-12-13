// `equals`, `hashCode` and `toString` of JDK interfaces that redeclare them.
import java.util.{
  AbstractList, AbstractQueue, ArrayList, Collection, Collections, Comparator, LinkedList, Queue, SortedMap, TreeMap
}

object jdkredeclared:
  def collection(x: Collection[String]): Unit =
    println(s"${x.equals(x)} ${x.hashCode()} ${x.hashCode} ${x.toString()}")

  def queue(x: Queue[String]): Unit =
    println(s"${x.equals(x)} ${x.hashCode()} ${x.toString()}")

  def list(x: java.util.List[String]): Unit =
    println(s"${x.equals(Collections.singletonList("a"))} ${x.hashCode()}")

  def set(x: java.util.Set[String]): Unit =
    println(s"${x.equals(Collections.singleton("a"))} ${x.hashCode()}")

  def arrayList(x: ArrayList[String]): Unit =
    println(s"${x.equals(x)} ${x.hashCode()}")

  def map(x: SortedMap[String, String]): Unit =
    println(s"${x.equals(x)} ${x.hashCode()}")

  def entry(x: java.util.Map.Entry[String, String]): Unit =
    println(s"${x.equals(x)} ${x.hashCode()}")

  def chars(x: CharSequence): Unit =
    println(x.toString())

  def path(x: java.nio.file.Path): Unit =
    println(s"${x.toString()} ${x.equals(x)} ${x.hashCode() == x.hashCode}")

  def bounded[T <: Queue[String]](x: T): Unit =
    println(s"${x.equals(x)} ${x.hashCode()} ${x == x} ${x.##}")

  def wildcard(x: Collection[?]): Int = x.hashCode()

  def closures(x: Queue[String]): Boolean =
    val equal = x.equals
    val hash = () => x.hashCode()
    equal(x) && hash() == x.hashCode()

  class Letters extends AbstractList[String]:
    def get(i: Int) = "g"
    def size = 2
    def hashes = hashCode() + this.hashCode() + super.hashCode()
    override def toString() = "L" + super.toString()

  class Empty extends AbstractQueue[String]:
    def offer(s: String) = false
    def peek() = null
    def poll() = null
    def size = 0
    def iterator = Collections.emptyIterator[String]
    def itself = equals(this)
    override def hashCode() = 7

  trait Hashed extends Queue[String]:
    def hash = hashCode() + this.hashCode()

  class HashedQueue extends LinkedList[String], Hashed

  class Same(s: String) extends CharSequence:
    def length = s.length
    def charAt(i: Int) = s.charAt(i)
    def subSequence(from: Int, to: Int) = Same(s.substring(from, to))
    override def toString() = s
    def shown = toString()

  def main(args: Array[String]): Unit =
    val linked = LinkedList[String]()
    linked.add("a")
    collection(linked)
    queue(linked)
    list(linked)
    bounded(linked)
    println(wildcard(linked))
    println(closures(linked))
    set(new java.util.TreeSet[String](linked))
    arrayList(ArrayList[String](linked))

    val sorted = new TreeMap[String, String]
    sorted.put("a", "b")
    map(sorted)
    entry(sorted.firstEntry())

    chars("abc")
    chars(Same("def").subSequence(1, 2))
    println(Same("def").shown)
    path(java.nio.file.Paths.get("/a/b"))

    val byLength: Comparator[String] = (a, b) => a.length - b.length
    println(byLength.equals(byLength))

    val letters = Letters()
    println(letters.hashes)
    println(letters.toString)
    println(Empty().itself)
    println((Empty(): Queue[String]).hashCode())
    val hashed = HashedQueue()
    hashed.add("a")
    println(hashed.hash)
