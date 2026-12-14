import java.nio.charset.{Charset, StandardCharsets}
import java.util.{ArrayList, Arrays, BitSet, Collections, Comparator, HashMap, Optional, SortedMap, TreeMap, TreeSet, Vector}
import java.util.concurrent.{CompletableFuture, ConcurrentHashMap, ForkJoinPool}
import java.util.concurrent.atomic.LongAdder
import java.util.function.{BiConsumer, Consumer, Predicate, Supplier, Function as JF}
import java.util.regex.Pattern
import java.util.stream.{Collectors, DoubleStream, LongStream, Stream, StreamSupport}

class Animal(val age: Int) extends Comparable[Animal] {
  def compareTo(other: Animal): Int = age - other.age
  override def toString = s"${getClass.getSimpleName}$age"
}
class Dog(age: Int) extends Animal(age)

def one[A](a: A): Stream[A] = Stream.of(a)
def two[A](a: A, b: A) = Stream.of(a, b)
def all[A](as: A*) = Stream.of(as*)

def streams(): Unit =
  println(Stream.of(1, 2).map(_ + 1).toList)
  println(Stream.of(1).map(_ + 1).toList)
  println(Stream.of[Int](1, 2).map(_ + 1).toList)
  println(Stream.of("a", "b").map(_ + "c").toList)
  println(one(1).toList)
  println(two("a", "bc").map(_.length).toList)
  println(all(1, 2, 3).count())
  println(Stream.of(Array("a", "b")*).count())
  println(Stream.of().count())
  println(LongStream.of(1L, 2L).sum())
  println(DoubleStream.of(1.5, 2.5).sum())
  val twice: BiConsumer[Int, Object] = (i, c) => c.asInstanceOf[Consumer[Int]].accept(i * 2)
  println(Stream.of(1, 2).mapMulti[Int](twice).toList)

def collectors(): Unit =
  val length: JF[String, Int] = _.length
  val sum: Integer = Stream.of("a", "bc").collect(Collectors.summingInt((s: String) => s.length))
  println(sum.intValue + 1)
  println(Stream.of("a", "bc", "d").collect(Collectors.groupingBy(length)))
  println(Stream.of("a", "bc", "d").collect(Collectors.groupingBy(length, Collectors.counting())))
  println(Stream.of("a", "bc").collect(Collectors.toMap(length, length)))

def copies(): Unit =
  val l = new ArrayList[String]()
  l.add("a")
  println(new ArrayList[CharSequence](l))
  println(ArrayList[CharSequence](l))
  println(new ArrayList(l).get(0).length)
  val m = new HashMap[String, Integer]()
  m.put("k", 1)
  println(new TreeMap[String, Number](m))
  val sorted: SortedMap[String, Integer] = new TreeMap[String, Integer](m)
  println(new TreeMap[String, Number](sorted))
  println(new TreeMap[String, Int](Comparator.reverseOrder[String]()))
  val any: Predicate[Object] = _ => true
  val pool = new ForkJoinPool(1, ForkJoinPool.defaultForkJoinWorkerThreadFactory, null, false, 1, 2, 1, any, 1L,
    java.util.concurrent.TimeUnit.SECONDS)
  println(pool.getParallelism)
  pool.shutdown()

def companions(): Unit =
  println(TreeMap[String, String]().size())
  println(TreeSet[String](ArrayList[String]()).size())
  val t: TreeMap[String, Int] = TreeMap()
  println(t)
  println(BitSet.valueOf(Array(5L)))
  println(BitSet().cardinality())

def objectFunctions(): Unit =
  val g: JF[Object, String] = o => o.toString
  println(Optional.of(1).map(g))
  println(Stream.of(1, 2).map(g).toList)
  val small: Predicate[Object] = _.toString.length < 2
  println(Optional.of(10).filter(small))

def comparables(): Unit =
  val dogs = Arrays.asList(Dog(3), Dog(1), Dog(2))
  Collections.sort(dogs)
  println(dogs)
  val oldest: Dog = Collections.max(dogs)
  println(oldest.age + Collections.min(dogs).age)
  println(Collections.max(Arrays.asList[Integer](1, 3, 2)) + 1)
  val kennel = Array(Dog(5), Dog(4))
  Arrays.parallelSort(kennel)
  println(kennel.toList)
  dogs.sort(Comparator.reverseOrder[Dog]())
  println(dogs)
  dogs.sort(Comparator.comparing((d: Dog) => d).thenComparing((d: Dog) => d.toString))
  println(dogs)

def sequences(): Unit =
  println(java.util.List.of(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11).get(10) + 1)
  println(java.util.List.of(Array("a", "b")*).get(0).length)
  println(java.util.Set.of(Array("a")*).iterator().next().length)
  val l = new ArrayList[Any]()
  println(Collections.addAll(l, 1, 2))
  println(l)
  val f = CompletableFuture.completedFuture("done")
  CompletableFuture.allOf(f, f).join()
  println(CompletableFuture.anyOf(f).join())
  val spliterators: Supplier[java.util.Spliterator[String]] = () => Arrays.spliterator(Array("x", "y"))
  println(StreamSupport.stream(spliterators, 0, false).map(_.length).toList)

class Adder extends LongAdder:
  override def sum(): Long = super.sum() + 1

class Adder2 extends LongAdder:
  override def sum: Long = super.sum + 2

def emptyClauses(): Unit =
  val v = new Vector[Int]()
  v.add(1)
  println(v.firstElement() + v.lastElement + v.capacity())
  println(v.elements().nextElement())
  val a = new LongAdder
  a.add(3)
  println(a.sum() + a.sum)
  println(Adder().sum() + Adder().sum + Adder2().sum)
  println(Pattern.compile("a+").pattern() + Pattern.compile("b").flags())
  val pattern: () => String = Pattern.compile("c").pattern
  println(pattern())
  println(ConcurrentHashMap.newKeySet[String]().size() + ConcurrentHashMap.newKeySet[String].size)
  println(java.net.ServerSocket(0).isClosed())

def fields(): Unit =
  import StandardCharsets.US_ASCII.name as ascii
  val c: Charset = StandardCharsets.US_ASCII
  c match
    case StandardCharsets.UTF_8 => println("utf")
    case StandardCharsets.US_ASCII => println(ascii())
  val order: String.CASE_INSENSITIVE_ORDER.type = String.CASE_INSENSITIVE_ORDER
  println(order.compare("a", "A"))

@main def jdkcalls =
  streams()
  collectors()
  copies()
  companions()
  objectFunctions()
  comparables()
  sequences()
  emptyClauses()
  fields()
