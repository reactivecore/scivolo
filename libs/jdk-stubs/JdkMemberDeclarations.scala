// The JDK's declarations of classes javalib or nativelib also defines that every compile, nativelib's
// too, sees over theirs (ADR 0072), as JdkDeclarations.scala's: a type parameter is `<: Object` where
// an array of it erases to Java's `Object[]`; a class Scala Native renames is declared under its name.
import scala.annotation.static

package java.lang {
  abstract class ClassLoader {
    def loadClass(name: String): Class[?] = null
    def getResource(name: String): java.net.URL = null
    def getResources(name: String): java.util.Enumeration[java.net.URL] = null
    def clearAssertionStatus(): Unit = ()
    def setClassAssertionStatus(className: String, enabled: scala.Boolean): Unit = ()
    def setDefaultAssertionStatus(enabled: scala.Boolean): Unit = ()
    def setPackageAssertionStatus(packageName: String, enabled: scala.Boolean): Unit = ()
  }

  class Runtime private () {
    def totalMemory(): scala.Long = 0L
    def maxMemory(): scala.Long = 0L
    def freeMemory(): scala.Long = 0L
  }

  final class System
  object System {
    @static val in: java.io.InputStream = null
    @static val out: java.io.PrintStream = null
    @static val err: java.io.PrintStream = null
    @static def console(): java.io.Console = null
  }

  final class _String
  object _String {
    @static val CASE_INSENSITIVE_ORDER: java.util.Comparator[String] = null
    @static def join(delimiter: CharSequence, elements: CharSequence*): String = null
    @static def join(delimiter: CharSequence, elements: Iterable[? <: CharSequence]): String = null
  }
}

// The members of `Object` the JDK's interfaces redeclare, which dotty finds in them.
package java.lang {
  trait CharSequence { def toString(): String }
  trait ProcessHandle {
    def equals(other: Any): scala.Boolean
    def hashCode(): Int
  }
}

package java.security {
  trait Principal {
    def equals(another: Any): scala.Boolean
    def hashCode(): Int
    def toString(): String
  }
}

package java.util {
  trait Comparator[T] {
    def equals(obj: Any): scala.Boolean
    def thenComparing(other: Comparator[? >: T]): Comparator[T] = null
    def thenComparing[U](keyExtractor: function.Function[? >: T, ? <: U], keyComparator: Comparator[? >: U]): Comparator[T] = null
    def thenComparing[U <: Comparable[? >: U]](keyExtractor: function.Function[? >: T, ? <: U]): Comparator[T] = null
  }
  object Comparator {
    @static def reverseOrder[T <: Comparable[? >: T]](): Comparator[T] = null
    @static def naturalOrder[T <: Comparable[? >: T]](): Comparator[T] = null
    @static def comparing[T, U](keyExtractor: function.Function[? >: T, ? <: U], keyComparator: Comparator[? >: U]): Comparator[T] =
      null
    @static def comparing[T, U <: Comparable[? >: U]](keyExtractor: function.Function[? >: T, ? <: U]): Comparator[T] = null
  }
  trait Collection[E] {
    def equals(o: Any): scala.Boolean
    def hashCode(): Int
  }
  trait Set[E] extends Collection[E] {
    def equals(o: Any): scala.Boolean
    def hashCode(): Int
  }
  object Set {
    @static def of[E](): Set[E] = null
    @static def of[E](e1: E): Set[E] = null
    @static def of[E](e1: E, e2: E): Set[E] = null
    @static def of[E](e1: E, e2: E, e3: E): Set[E] = null
    @static def of[E](e1: E, e2: E, e3: E, e4: E): Set[E] = null
    @static def of[E](e1: E, e2: E, e3: E, e4: E, e5: E): Set[E] = null
    @static def of[E](e1: E, e2: E, e3: E, e4: E, e5: E, e6: E): Set[E] = null
    @static def of[E](e1: E, e2: E, e3: E, e4: E, e5: E, e6: E, e7: E): Set[E] = null
    @static def of[E](e1: E, e2: E, e3: E, e4: E, e5: E, e6: E, e7: E, e8: E): Set[E] = null
    @static def of[E](e1: E, e2: E, e3: E, e4: E, e5: E, e6: E, e7: E, e8: E, e9: E): Set[E] = null
    @static def of[E](e1: E, e2: E, e3: E, e4: E, e5: E, e6: E, e7: E, e8: E, e9: E, e10: E): Set[E] = null
    @static def of[E <: Object](elements: E*): Set[E] = null
  }
  trait Map[K, V] {
    def equals(o: Any): scala.Boolean
    def hashCode(): Int
  }
  object Map {
    trait Entry[K, V] {
      def equals(o: Any): scala.Boolean
      def hashCode(): Int
    }
    @static def ofEntries[K, V](entries: Entry[? <: K, ? <: V]*): Map[K, V] = null
  }
}

package java.lang.ref {
  abstract class Reference[T]
  class SoftReference[T] extends Reference[T] { def get(): T = null.asInstanceOf[T] }
  class WeakReference[T] extends Reference[T]
  class PhantomReference[T] extends Reference[T] { def get(): T = null.asInstanceOf[T] }
  class ReferenceQueue[T] {
    def poll(): Reference[? <: T] = null
    def remove(timeout: scala.Long): Reference[? <: T] = null
    def remove(): Reference[? <: T] = null
  }
}

package java.lang.reflect {
  class AccessibleObject {
    def setAccessible(flag: scala.Boolean): Unit = ()
    final def trySetAccessible(): scala.Boolean = false
    def isAccessible(): scala.Boolean = false
    final def canAccess(obj: Object): scala.Boolean = false
  }

  final class Array
  object Array {
    @static def newInstance(componentType: Class[?], length: Int): Object = null
    @static def newInstance(componentType: Class[?], dimensions: Int*): Object = null
  }
}

package java.nio.charset {
  final class StandardCharsets
  object StandardCharsets {
    @static val ISO_8859_1: Charset = null
    @static val US_ASCII: Charset = null
    @static val UTF_8: Charset = null
    @static val UTF_16BE: Charset = null
    @static val UTF_16LE: Charset = null
    @static val UTF_16: Charset = null
  }
}
package java.nio.file {
  trait Path {
    def toRealPath(options: LinkOption*): Path
    def equals(other: Any): scala.Boolean
    def hashCode(): Int
    def toString(): String
  }
}

package java.util {
  final class Arrays
  object Arrays {
    @static def sort(a: Array[Int]): Unit = ()
    @static def sort(a: Array[Int], fromIndex: Int, toIndex: Int): Unit = ()
    @static def sort(a: Array[scala.Long]): Unit = ()
    @static def sort(a: Array[scala.Long], fromIndex: Int, toIndex: Int): Unit = ()
    @static def sort(a: Array[scala.Short]): Unit = ()
    @static def sort(a: Array[scala.Short], fromIndex: Int, toIndex: Int): Unit = ()
    @static def sort(a: Array[Char]): Unit = ()
    @static def sort(a: Array[Char], fromIndex: Int, toIndex: Int): Unit = ()
    @static def sort(a: Array[scala.Byte]): Unit = ()
    @static def sort(a: Array[scala.Byte], fromIndex: Int, toIndex: Int): Unit = ()
    @static def sort(a: Array[scala.Float]): Unit = ()
    @static def sort(a: Array[scala.Float], fromIndex: Int, toIndex: Int): Unit = ()
    @static def sort(a: Array[scala.Double]): Unit = ()
    @static def sort(a: Array[scala.Double], fromIndex: Int, toIndex: Int): Unit = ()
    @static def sort(a: Array[Object]): Unit = ()
    @static def sort(a: Array[Object], fromIndex: Int, toIndex: Int): Unit = ()
    @static def sort[T <: Object](a: Array[T], c: Comparator[? >: T]): Unit = ()
    @static def sort[T <: Object](a: Array[T], fromIndex: Int, toIndex: Int, c: Comparator[? >: T]): Unit = ()
    @static def copyOf[T <: Object](original: Array[T], newLength: Int): Array[T] = original
    @static def copyOf[T <: Object, U <: Object](original: Array[U], newLength: Int, newType: Class[? <: Array[T]]): Array[T] =
      null
    @static def copyOf(original: Array[scala.Byte], newLength: Int): Array[scala.Byte] = original
    @static def copyOf(original: Array[scala.Short], newLength: Int): Array[scala.Short] = original
    @static def copyOf(original: Array[Int], newLength: Int): Array[Int] = original
    @static def copyOf(original: Array[scala.Long], newLength: Int): Array[scala.Long] = original
    @static def copyOf(original: Array[Char], newLength: Int): Array[Char] = original
    @static def copyOf(original: Array[scala.Float], newLength: Int): Array[scala.Float] = original
    @static def copyOf(original: Array[scala.Double], newLength: Int): Array[scala.Double] = original
    @static def copyOf(original: Array[scala.Boolean], newLength: Int): Array[scala.Boolean] = original
    @static def parallelSort(a: Array[scala.Byte]): Unit = ()
    @static def parallelSort(a: Array[scala.Byte], fromIndex: Int, toIndex: Int): Unit = ()
    @static def parallelSort(a: Array[Char]): Unit = ()
    @static def parallelSort(a: Array[Char], fromIndex: Int, toIndex: Int): Unit = ()
    @static def parallelSort(a: Array[scala.Short]): Unit = ()
    @static def parallelSort(a: Array[scala.Short], fromIndex: Int, toIndex: Int): Unit = ()
    @static def parallelSort(a: Array[Int]): Unit = ()
    @static def parallelSort(a: Array[Int], fromIndex: Int, toIndex: Int): Unit = ()
    @static def parallelSort(a: Array[scala.Long]): Unit = ()
    @static def parallelSort(a: Array[scala.Long], fromIndex: Int, toIndex: Int): Unit = ()
    @static def parallelSort(a: Array[scala.Float]): Unit = ()
    @static def parallelSort(a: Array[scala.Float], fromIndex: Int, toIndex: Int): Unit = ()
    @static def parallelSort(a: Array[scala.Double]): Unit = ()
    @static def parallelSort(a: Array[scala.Double], fromIndex: Int, toIndex: Int): Unit = ()
    @static def parallelSort[T <: Comparable[? >: T]](a: Array[T]): Unit = ()
    @static def parallelSort[T <: Comparable[? >: T]](a: Array[T], fromIndex: Int, toIndex: Int): Unit = ()
    @static def parallelSort[T <: Object](a: Array[T], cmp: Comparator[? >: T]): Unit = ()
    @static def parallelSort[T <: Object](a: Array[T], fromIndex: Int, toIndex: Int, cmp: Comparator[? >: T]): Unit = ()
    @static def spliterator[T <: Object](array: Array[T]): Spliterator[T] = null
    @static def spliterator[T <: Object](array: Array[T], startInclusive: Int, endExclusive: Int): Spliterator[T] = null
    @static def spliterator(array: Array[Int]): Spliterator.OfInt = null
    @static def spliterator(array: Array[Int], startInclusive: Int, endExclusive: Int): Spliterator.OfInt = null
    @static def spliterator(array: Array[scala.Long]): Spliterator.OfLong = null
    @static def spliterator(array: Array[scala.Long], startInclusive: Int, endExclusive: Int): Spliterator.OfLong = null
    @static def spliterator(array: Array[scala.Double]): Spliterator.OfDouble = null
    @static def spliterator(array: Array[scala.Double], startInclusive: Int, endExclusive: Int): Spliterator.OfDouble = null
  }

  trait Spliterator[T]
  object Spliterator {
    @static final val ORDERED = 16
    @static final val DISTINCT = 1
    @static final val SORTED = 4
    @static final val SIZED = 64
    @static final val NONNULL = 256
    @static final val IMMUTABLE = 1024
    @static final val CONCURRENT = 4096
    @static final val SUBSIZED = 16384
    trait OfInt
    trait OfLong
    trait OfDouble
  }

  class Collections
  object Collections {
    @static def sort[T <: Comparable[? >: T]](list: List[T]): Unit = ()
    @static def sort[T](list: List[T], c: Comparator[? >: T]): Unit = ()
    @static def min[T <: Object & Comparable[? >: T]](coll: Collection[? <: T]): T = null.asInstanceOf[T]
    @static def min[T](coll: Collection[? <: T], comp: Comparator[? >: T]): T = null.asInstanceOf[T]
    @static def max[T <: Object & Comparable[? >: T]](coll: Collection[? <: T]): T = null.asInstanceOf[T]
    @static def max[T](coll: Collection[? <: T], comp: Comparator[? >: T]): T = null.asInstanceOf[T]
    @static def addAll[T <: Object](c: Collection[? >: T], elements: T*): scala.Boolean = false
  }

  trait Enumeration[E] { def asIterator(): Iterator[E] = null }

  final class Formatter {
    def format(format: String, args: Object*): Formatter = this
    def format(l: Locale, format: String, args: Object*): Formatter = this
  }
}

// The objects javalib declares private, which stand for the JDK's statics of their classes.
package java.io {
  class RandomAccessFile
  object RandomAccessFile
}
package java.util.zip {
  class Inflater
  object Inflater
  class InflaterInputStream
  object InflaterInputStream
}

package java.util.zip {
  class ZipFile { def stream(): java.util.stream.Stream[? <: ZipEntry] = null }
  object ZipFile {
    @static final val OPEN_READ = 1
    @static final val OPEN_DELETE = 4
  }
}
package java.util {
  abstract class AbstractList[E] extends AbstractCollection[E] with List[E] {
    protected def removeRange(fromIndex: Int, toIndex: Int): Unit = ()
  }
  object AbstractList
  class BitSet
  object BitSet {
    @static def valueOf(longs: Array[scala.Long]): BitSet = null
    @static def valueOf(lb: java.nio.LongBuffer): BitSet = null
    @static def valueOf(bytes: Array[scala.Byte]): BitSet = null
    @static def valueOf(bb: java.nio.ByteBuffer): BitSet = null
  }
  trait SequencedMap[K, V]
  object SequencedMap
  final class SplittableRandom
  object SplittableRandom
  class TreeMap[K, V](comparator: Comparator[? >: K]) {
    def this() = this(null: Comparator[? >: K])
    def this(m: Map[? <: K, ? <: V]) = this()
    def this(m: SortedMap[K, ? <: V]) = this()
  }
  object TreeMap
  class TreeSet[E]
  object TreeSet
}

package java.util {
  final class Optional[T] private () {
    def flatMap[U](mapper: function.Function[? >: T, ? <: Optional[? <: U]]): Optional[U] = null
  }

  abstract class ResourceBundle
  object ResourceBundle { @static def getBundle(baseName: String): ResourceBundle = null }

  class Properties extends Hashtable[Object, Object] {
    override def size(): Int = 0
    override def isEmpty(): scala.Boolean = true
    override def keys(): Enumeration[Object] = null
    override def elements(): Enumeration[Object] = null
    override def contains(value: Object): scala.Boolean = false
    override def containsValue(value: Object): scala.Boolean = false
    override def containsKey(key: Object): scala.Boolean = false
    override def get(key: Object): Object = null
    override def put(key: Object, value: Object): Object = null
    override def remove(key: Object): Object = null
    override def putAll(t: Map[? <: Object, ? <: Object]): Unit = ()
    override def clear(): Unit = ()
    override def toString(): String = null
    override def keySet(): Set[Object] = null
    override def values(): Collection[Object] = null
    override def entrySet(): Set[Map.Entry[Object, Object]] = null
    override def equals(o: Any): scala.Boolean = false
    override def hashCode(): Int = 0
    override def getOrDefault(key: Object, defaultValue: Object): Object = null
    override def forEach(action: function.BiConsumer[? >: Object, ? >: Object]): Unit = ()
    override def replaceAll(f: function.BiFunction[? >: Object, ? >: Object, ? <: Object]): Unit = ()
    override def putIfAbsent(key: Object, value: Object): Object = null
    override def remove(key: Object, value: Object): scala.Boolean = false
    override def replace(key: Object, oldValue: Object, newValue: Object): scala.Boolean = false
    override def replace(key: Object, value: Object): Object = null
    override def computeIfAbsent(key: Object, mappingFunction: function.Function[? >: Object, ? <: Object]): Object = null
    override def computeIfPresent(key: Object, remappingFunction: function.BiFunction[? >: Object, ? >: Object, ? <: Object]): Object =
      null
    override def compute(key: Object, remappingFunction: function.BiFunction[? >: Object, ? >: Object, ? <: Object]): Object = null
    override def merge(key: Object, value: Object, remappingFunction: function.BiFunction[? >: Object, ? >: Object, ? <: Object]): Object =
      null
    override def clone(): Object = null
  }
}

package java.util.function {
  trait BiConsumer[T, U] {
    def accept(t: T, u: U): Unit
    def andThen(after: BiConsumer[? >: T, ? >: U]): BiConsumer[T, U] = null
  }
}

package java.util.stream {
  import java.util.{Comparator, DoubleSummaryStatistics, IntSummaryStatistics, List, LongSummaryStatistics, Map, Optional, Set,
    Spliterator}
  import java.util.concurrent.ConcurrentMap
  import java.util.function.{BiConsumer, BiFunction, BinaryOperator, Consumer, Function as JFunction, Predicate, Supplier,
    ToDoubleFunction, ToIntFunction, ToLongFunction, UnaryOperator}

  trait Stream[T] extends BaseStream[T, Stream[T]] {
    def mapMulti[R](mapper: BiConsumer[? >: T, ? >: Consumer[R]]): Stream[R] = null
  }
  object Stream {
    @static def of[T](t: T): Stream[T] = null
    @static def of[T <: Object](values: T*): Stream[T] = null
    @static def iterate[T](seed: T, f: UnaryOperator[T]): Stream[T] = null
    @static def iterate[T](seed: T, hasNext: Predicate[? >: T], next: UnaryOperator[T]): Stream[T] = null
    @static def generate[T](s: Supplier[? <: T]): Stream[T] = null
  }

  final class Collectors
  object Collectors {
    @static def flatMapping[T, U, A, R](mapper: JFunction[? >: T, ? <: Stream[? <: U]], downstream: Collector[? >: U, A, R]):
      Collector[T, ?, R] = null
    @static def teeing[T, R1, R2, R](downstream1: Collector[? >: T, ?, R1], downstream2: Collector[? >: T, ?, R2],
        merger: BiFunction[? >: R1, ? >: R2, R]): Collector[T, ?, R] = null
    @static def toCollection[T, C <: java.util.Collection[T]](collectionFactory: Supplier[C]): Collector[T, ?, C] = null
    @static def toList[T](): Collector[T, ?, List[T]] = null
    @static def toUnmodifiableList[T](): Collector[T, ?, List[T]] = null
    @static def toSet[T](): Collector[T, ?, Set[T]] = null
    @static def toUnmodifiableSet[T](): Collector[T, ?, Set[T]] = null
    @static def joining(): Collector[CharSequence, ?, String] = null
    @static def joining(delimiter: CharSequence): Collector[CharSequence, ?, String] = null
    @static def joining(delimiter: CharSequence, prefix: CharSequence, suffix: CharSequence): Collector[CharSequence, ?, String] =
      null
    @static def mapping[T, U, A, R](mapper: JFunction[? >: T, ? <: U], downstream: Collector[? >: U, A, R]): Collector[T, ?, R] =
      null
    @static def filtering[T, A, R](predicate: Predicate[? >: T], downstream: Collector[? >: T, A, R]): Collector[T, ?, R] = null
    @static def counting[T](): Collector[T, ?, java.lang.Long] = null
    @static def minBy[T](comparator: Comparator[? >: T]): Collector[T, ?, Optional[T]] = null
    @static def maxBy[T](comparator: Comparator[? >: T]): Collector[T, ?, Optional[T]] = null
    @static def summingInt[T](mapper: ToIntFunction[? >: T]): Collector[T, ?, Integer] = null
    @static def summingLong[T](mapper: ToLongFunction[? >: T]): Collector[T, ?, java.lang.Long] = null
    @static def summingDouble[T](mapper: ToDoubleFunction[? >: T]): Collector[T, ?, java.lang.Double] = null
    @static def averagingInt[T](mapper: ToIntFunction[? >: T]): Collector[T, ?, java.lang.Double] = null
    @static def averagingLong[T](mapper: ToLongFunction[? >: T]): Collector[T, ?, java.lang.Double] = null
    @static def averagingDouble[T](mapper: ToDoubleFunction[? >: T]): Collector[T, ?, java.lang.Double] = null
    @static def reducing[T](identity: T, op: BinaryOperator[T]): Collector[T, ?, T] = null
    @static def reducing[T](op: BinaryOperator[T]): Collector[T, ?, Optional[T]] = null
    @static def reducing[T, U](identity: U, mapper: JFunction[? >: T, ? <: U], op: BinaryOperator[U]): Collector[T, ?, U] = null
    @static def groupingBy[T, K](classifier: JFunction[? >: T, ? <: K]): Collector[T, ?, Map[K, List[T]]] = null
    @static def groupingBy[T, K, A, D](classifier: JFunction[? >: T, ? <: K], downstream: Collector[? >: T, A, D]):
      Collector[T, ?, Map[K, D]] = null
    @static def groupingBy[T, K, D, A, M <: Map[K, D]](classifier: JFunction[? >: T, ? <: K], mapFactory: Supplier[M],
        downstream: Collector[? >: T, A, D]): Collector[T, ?, M] = null
    @static def groupingByConcurrent[T, K](classifier: JFunction[? >: T, ? <: K]): Collector[T, ?, ConcurrentMap[K, List[T]]] = null
    @static def groupingByConcurrent[T, K, A, D](classifier: JFunction[? >: T, ? <: K], downstream: Collector[? >: T, A, D]):
      Collector[T, ?, ConcurrentMap[K, D]] = null
    @static def groupingByConcurrent[T, K, A, D, M <: ConcurrentMap[K, D]](classifier: JFunction[? >: T, ? <: K],
        mapFactory: Supplier[M], downstream: Collector[? >: T, A, D]): Collector[T, ?, M] = null
    @static def partitioningBy[T](predicate: Predicate[? >: T]): Collector[T, ?, Map[java.lang.Boolean, List[T]]] = null
    @static def partitioningBy[T, D, A](predicate: Predicate[? >: T], downstream: Collector[? >: T, A, D]):
      Collector[T, ?, Map[java.lang.Boolean, D]] = null
    @static def toMap[T, K, U](keyMapper: JFunction[? >: T, ? <: K], valueMapper: JFunction[? >: T, ? <: U]):
      Collector[T, ?, Map[K, U]] = null
    @static def toMap[T, K, U](keyMapper: JFunction[? >: T, ? <: K], valueMapper: JFunction[? >: T, ? <: U],
        mergeFunction: BinaryOperator[U]): Collector[T, ?, Map[K, U]] = null
    @static def toMap[T, K, U, M <: Map[K, U]](keyMapper: JFunction[? >: T, ? <: K], valueMapper: JFunction[? >: T, ? <: U],
        mergeFunction: BinaryOperator[U], mapFactory: Supplier[M]): Collector[T, ?, M] = null
    @static def toUnmodifiableMap[T, K, U](keyMapper: JFunction[? >: T, ? <: K], valueMapper: JFunction[? >: T, ? <: U]):
      Collector[T, ?, Map[K, U]] = null
    @static def toUnmodifiableMap[T, K, U](keyMapper: JFunction[? >: T, ? <: K], valueMapper: JFunction[? >: T, ? <: U],
        mergeFunction: BinaryOperator[U]): Collector[T, ?, Map[K, U]] = null
    @static def toConcurrentMap[T, K, U](keyMapper: JFunction[? >: T, ? <: K], valueMapper: JFunction[? >: T, ? <: U]):
      Collector[T, ?, ConcurrentMap[K, U]] = null
    @static def toConcurrentMap[T, K, U](keyMapper: JFunction[? >: T, ? <: K], valueMapper: JFunction[? >: T, ? <: U],
        mergeFunction: BinaryOperator[U]): Collector[T, ?, ConcurrentMap[K, U]] = null
    @static def toConcurrentMap[T, K, U, M <: ConcurrentMap[K, U]](keyMapper: JFunction[? >: T, ? <: K],
        valueMapper: JFunction[? >: T, ? <: U], mergeFunction: BinaryOperator[U], mapFactory: Supplier[M]): Collector[T, ?, M] =
      null
    @static def summarizingInt[T](mapper: ToIntFunction[? >: T]): Collector[T, ?, IntSummaryStatistics] = null
    @static def summarizingLong[T](mapper: ToLongFunction[? >: T]): Collector[T, ?, LongSummaryStatistics] = null
    @static def summarizingDouble[T](mapper: ToDoubleFunction[? >: T]): Collector[T, ?, DoubleSummaryStatistics] = null
  }

  final class StreamSupport
  object StreamSupport {
    @static def stream[T](spliterator: Spliterator[T], parallel: scala.Boolean): Stream[T] = null
    @static def stream[T](supplier: Supplier[? <: Spliterator[T]], characteristics: Int, parallel: scala.Boolean): Stream[T] = null
    @static def intStream(spliterator: Spliterator.OfInt, parallel: scala.Boolean): IntStream = null
    @static def intStream(supplier: Supplier[? <: Spliterator.OfInt], characteristics: Int, parallel: scala.Boolean): IntStream =
      null
    @static def longStream(spliterator: Spliterator.OfLong, parallel: scala.Boolean): LongStream = null
    @static def longStream(supplier: Supplier[? <: Spliterator.OfLong], characteristics: Int, parallel: scala.Boolean): LongStream =
      null
    @static def doubleStream(spliterator: Spliterator.OfDouble, parallel: scala.Boolean): DoubleStream = null
    @static def doubleStream(supplier: Supplier[? <: Spliterator.OfDouble], characteristics: Int, parallel: scala.Boolean):
      DoubleStream = null
  }

  trait IntStream extends BaseStream[Integer, IntStream] {
    def sequential(): IntStream
    def parallel(): IntStream
    def iterator(): java.util.PrimitiveIterator.OfInt
  }
  trait LongStream extends BaseStream[java.lang.Long, LongStream] {
    def sequential(): LongStream
    def parallel(): LongStream
    def iterator(): java.util.PrimitiveIterator.OfLong
  }
  trait DoubleStream extends BaseStream[java.lang.Double, DoubleStream] {
    def sequential(): DoubleStream
    def parallel(): DoubleStream
    def iterator(): java.util.PrimitiveIterator.OfDouble
  }
}

package java.util.concurrent {
  import java.util.function.Function as JFunction

  trait ExecutorService extends Executor {
    def submit[T](task: Callable[T]): Future[T]
    def submit[T](task: Runnable, result: T): Future[T]
    def submit(task: Runnable): Future[?]
    def invokeAll[T](tasks: java.util.Collection[? <: Callable[T]]): java.util.List[Future[T]]
    def invokeAll[T](tasks: java.util.Collection[? <: Callable[T]], timeout: Long, unit: TimeUnit): java.util.List[Future[T]]
    def invokeAny[T](tasks: java.util.Collection[? <: Callable[T]]): T
    def invokeAny[T](tasks: java.util.Collection[? <: Callable[T]], timeout: Long, unit: TimeUnit): T
  }
  trait ScheduledExecutorService extends ExecutorService {
    def schedule(command: Runnable, delay: Long, unit: TimeUnit): ScheduledFuture[?]
    def schedule[V](callable: Callable[V], delay: Long, unit: TimeUnit): ScheduledFuture[V]
    def scheduleAtFixedRate(command: Runnable, initialDelay: Long, period: Long, unit: TimeUnit): ScheduledFuture[?]
    def scheduleWithFixedDelay(command: Runnable, initialDelay: Long, delay: Long, unit: TimeUnit): ScheduledFuture[?]
  }
  class ScheduledThreadPoolExecutor(corePoolSize: Int) {
    def schedule(command: Runnable, delay: Long, unit: TimeUnit): ScheduledFuture[?] = null
    def schedule[V](callable: Callable[V], delay: Long, unit: TimeUnit): ScheduledFuture[V] = null
    def scheduleAtFixedRate(command: Runnable, initialDelay: Long, period: Long, unit: TimeUnit): ScheduledFuture[?] = null
    def scheduleWithFixedDelay(command: Runnable, initialDelay: Long, delay: Long, unit: TimeUnit): ScheduledFuture[?] = null
  }
  class ForkJoinPool(parallelism: Int) {
    def this() = this(1)
    def this(parallelism: Int, factory: ForkJoinPool.ForkJoinWorkerThreadFactory, handler: Thread.UncaughtExceptionHandler,
        asyncMode: Boolean) = this(1)
    def this(parallelism: Int, factory: ForkJoinPool.ForkJoinWorkerThreadFactory, handler: Thread.UncaughtExceptionHandler,
        asyncMode: Boolean, corePoolSize: Int, maximumPoolSize: Int, minimumRunnable: Int,
        saturate: java.util.function.Predicate[? >: ForkJoinPool], keepAliveTime: Long, unit: TimeUnit) = this(1)
  }
  object ForkJoinPool { trait ForkJoinWorkerThreadFactory }
  trait CompletionStage[T <: Object] {
    def applyToEither[U <: Object](other: CompletionStage[? <: T], fn: JFunction[? >: T, U]): CompletionStage[U]
    def applyToEitherAsync[U <: Object](other: CompletionStage[? <: T], fn: JFunction[? >: T, U]): CompletionStage[U]
    def applyToEitherAsync[U <: Object](other: CompletionStage[? <: T], fn: JFunction[? >: T, U], executor: Executor):
      CompletionStage[U]
  }
  abstract class CompletableFuture[T <: Object] extends Future[T] with CompletionStage[T] {
    override def applyToEither[U <: Object](other: CompletionStage[? <: T], fn: JFunction[? >: T, U]): CompletableFuture[U] =
      null
    override def applyToEitherAsync[U <: Object](other: CompletionStage[? <: T], fn: JFunction[? >: T, U]):
      CompletableFuture[U] = null
    override def applyToEitherAsync[U <: Object](other: CompletionStage[? <: T], fn: JFunction[? >: T, U], executor: Executor):
      CompletableFuture[U] = null
  }
  abstract class ForkJoinTask[V]
  object ForkJoinTask {
    @static def adapt(runnable: Runnable): ForkJoinTask[?] = null
    @static def adapt[T](runnable: Runnable, result: T): ForkJoinTask[T] = null
    @static def adapt[T](callable: Callable[? <: T]): ForkJoinTask[T] = null
    @static def adaptInterruptible[T](callable: Callable[? <: T]): ForkJoinTask[T] = null
  }
  class ThreadLocalRandom extends java.util.Random {
    override def nextInt(): Int = 0
    override def nextInt(bound: Int): Int = 0
    override def nextInt(origin: Int, bound: Int): Int = 0
    override def nextBoolean(): Boolean = false
    override def nextLong(): Long = 0L
    override def nextLong(bound: Long): Long = 0L
    override def nextLong(origin: Long, bound: Long): Long = 0L
    override def nextFloat(): Float = 0f
    override def nextFloat(bound: Float): Float = 0f
    override def nextFloat(origin: Float, bound: Float): Float = 0f
    override def nextDouble(): Double = 0d
    override def nextDouble(bound: Double): Double = 0d
    override def nextDouble(origin: Double, bound: Double): Double = 0d
  }
}

package java.lang.invoke {
  abstract class _VarHandle {
    @native def get(args: Object*): Object
    @native def set(args: Object*): Unit
    @native def getVolatile(args: Object*): Object
    @native def setVolatile(args: Object*): Unit
    @native def getAcquire(args: Object*): Object
    @native def setRelease(args: Object*): Unit
    @native def getOpaque(args: Object*): Object
    @native def setOpaque(args: Object*): Unit
    @native def compareAndSet(args: Object*): scala.Boolean
    @native def compareAndExchange(args: Object*): Object
    @native def compareAndExchangeAcquire(args: Object*): Object
    @native def compareAndExchangeRelease(args: Object*): Object
    @native def weakCompareAndSetPlain(args: Object*): scala.Boolean
    @native def weakCompareAndSet(args: Object*): scala.Boolean
    @native def weakCompareAndSetAcquire(args: Object*): scala.Boolean
    @native def weakCompareAndSetRelease(args: Object*): scala.Boolean
    @native def getAndSet(args: Object*): Object
    @native def getAndSetAcquire(args: Object*): Object
    @native def getAndSetRelease(args: Object*): Object
    @native def getAndAdd(args: Object*): Object
    @native def getAndAddAcquire(args: Object*): Object
    @native def getAndAddRelease(args: Object*): Object
    @native def getAndBitwiseOr(args: Object*): Object
    @native def getAndBitwiseOrRelease(args: Object*): Object
    @native def getAndBitwiseOrAcquire(args: Object*): Object
    @native def getAndBitwiseAnd(args: Object*): Object
    @native def getAndBitwiseAndRelease(args: Object*): Object
    @native def getAndBitwiseAndAcquire(args: Object*): Object
    @native def getAndBitwiseXor(args: Object*): Object
    @native def getAndBitwiseXorRelease(args: Object*): Object
    @native def getAndBitwiseXorAcquire(args: Object*): Object
  }
}

package scala.scalanative.runtime {
  final class _Class[T] {
    def getCanonicalName(): String = null
    def getField(name: String): java.lang.reflect.Field = null
    def getMethod(name: String, parameterTypes: Class[?]*): java.lang.reflect.Method = null
  }
  object _Class {
    @static def forName(className: String): Class[?] = null
    @static def forName(name: String, initialize: scala.Boolean, loader: ClassLoader): Class[?] = null
    @static def forName(module: Module, name: String): Class[?] = null
  }
}
