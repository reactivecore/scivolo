import scala.scalanative.meta.LinktimeInfo
import scala.scalanative.runtime.{RawPtr, fromRawPtr, toRawPtr}
import scala.scalanative.unsafe.*
import scala.util.Try
import scala.util.boundary, boundary.break

/** `stackalloc`s whose memory is no fixed part of the frame: scanned by the collector, new in each
 *  iteration of a loop, kept while a pointer to it is, and released again.
 */
object stackallocs {
  type Node = CStruct2[Int, Ptr[Byte]]

  final class Cell(val value: Int)

  def main(args: Array[String]): Unit = {
    val one = args.length + 1
    println(s"scanned: ${scanned(1000 * one)}")
    println(s"zeroed: ${zeroed(64 * one)}")
    println(s"aligned to 16 bytes: ${(1 to 8).forall(i => aligned(i * one))}")
    Held.run(one)
    Kept.run(one)
    println(s"larger than the stack: ${large()}")
    println(s"calls: ${calls(200000, 2048 * one)} $small")
    println(s"dynamic count: ${iterations(200000, 2048 * one)} $small")
    Released.run()
  }

  @noinline def fill(cells: Ptr[Cell], n: Int): Unit = {
    var i = 0
    while (i < n) {
      cells(i) = new Cell(i)
      i += 1
    }
  }

  /** Collects, then overwrites the memory that became free with arrays of 1 KB and small objects. */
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
    i = 0
    while (i < 100000) {
      sum += new Cell(-1).value
      i += 1
    }
    sum
  }

  @noinline def aligned(n: Int): Boolean = stackalloc[Byte](n).toLong % 16 == 0

  @noinline def scanned(n: Int): Int = {
    val cells = stackalloc[Cell](n)
    fill(cells, n)
    collect()
    var sum = 0
    var i = 0
    while (i < n) {
      sum += cells(i).value
      i += 1
    }
    sum
  }

  @noinline def zeroed(n: Int): Int = {
    var sum = 0
    var i = 0
    while (i < 1000) {
      val bytes = stackalloc[Byte](n)
      sum += bytes(n - 1)
      bytes(n - 1) = 1.toByte
      i += 1
    }
    sum
  }

  /** 16 MB of a constant count, outside loops. */
  @noinline def large(): Int = {
    val bytes = stackalloc[Byte](16777216)
    bytes(0) = 1.toByte
    bytes(16777215) = 2.toByte
    bytes(0) + bytes(16777215)
  }

  @noinline def call(n: Int): Int = {
    val bytes = stackalloc[Byte](n)
    bytes(n - 1) = 1.toByte
    bytes(n - 1)
  }

  def calls(times: Int, n: Int): Int = {
    var sum = 0
    var i = 0
    while (i < times) {
      sum += call(n)
      i += 1
    }
    sum
  }

  @noinline def iterations(times: Int, n: Int): Int = {
    var sum = 0
    var i = 0
    while (i < times) {
      val bytes = stackalloc[Byte](n)
      bytes(n - 1) = 1.toByte
      sum += bytes(n - 1)
      i += 1
    }
    sum
  }

  /** Whether the process never took more than 300 MB of memory, less than each loop allocates. The
   *  collector's heap has to be limited (`GC_MAXIMUM_HEAP_SIZE`), as it also grows to collect less.
   */
  def small: Boolean = {
    val usage = stackalloc[Long](32)
    Usage.getrusage(0, usage.asInstanceOf[Ptr[Byte]])
    // ru_maxrss follows two `timeval`s: bytes on macOS, kilobytes on Linux.
    val peak = if (LinktimeInfo.isMac) usage(4) else usage(4) * 1024
    peak > 0 && peak < 300L * 1024 * 1024
  }
}

/** Pointers to the memory of earlier iterations, read after a collection: each memory holds the
 *  number of its iteration, from 1. It is 1 KB, as the collector frees lines of 256 bytes and a
 *  living neighbour would keep less.
 */
object Kept {
  import stackallocs.{Node, collect}

  type Holder = CStruct2[Ptr[Int], Ptr[Byte]]

  final class Plain(val p: Ptr[Int])

  def run(one: Int): Unit = {
    val flag = one == 1
    println(s"list: ${list()}")
    println(s"list, dynamic count: ${listDynamic(one)}")
    println(s"holders: ${holders()}")
    println(s"exit merge: ${exitMerge(flag)}")
    println(s"exit merge, dynamic count: ${exitMergeDynamic(flag, one)}")
    println(s"first: ${first()}")
    println(s"getOrElse: ${getOrElse()}")
    println(s"tried: ${tried()}")
    println(s"through an object: ${throughObject()}")
    println(s"orElse: ${orElse()}")
    println(s"struct: ${struct()}")
    println(s"struct field: ${structField()}")
    println(s"C array: ${cArray()}")
    println(s"through memory: ${throughMemory()}")
    println(s"first holder: ${firstHolder()}")
    println(s"try and catch: ${tryCatch()}")
    println(s"handler: ${handler()}")
    println(s"retried: ${retried()}")
    println(s"break: ${broken(flag)}")
    println(s"match: ${matched()}")
    println(s"inline: ${inlined()}")
    println(s"returned: ${returned()}")
    println(s"nested: ${nested()}")
    println(s"after the loop: ${afterLoop(flag)}")
    println(s"condition: ${condition(flag)}")
    println(s"argv: ${argv()}")
    println(s"array: ${array()}")
    println(s"object: ${plain()}")
    println(s"closure: ${closure()}")
    println(s"captured var: ${captured()}")
    println(s"end of the memory: ${ends()}")
  }

  /** The number at `p`, after a collection. */
  @noinline def read(p: Ptr[Int]): Int = {
    collect()
    !p
  }

  /** The numbers in the list at `head`, at most ten. */
  @noinline def show(head: Ptr[Byte]): String = {
    var out = ""
    var at = head
    var steps = 0
    while (at != null && steps < 10) {
      val node = at.asInstanceOf[Ptr[Node]]
      out += node._1
      at = node._2
      steps += 1
    }
    out
  }

  @noinline def list(): String = {
    var head: Ptr[Byte] = null
    var i = 1
    while (i <= 3) {
      val node = stackalloc[Node](64)
      node._1 = i
      node._2 = head
      head = node.asInstanceOf[Ptr[Byte]]
      collect()
      i += 1
    }
    show(head)
  }

  @noinline def listDynamic(n: Int): String = {
    var head: Ptr[Byte] = null
    var i = 1
    while (i <= 3) {
      val node = stackalloc[Node](64 * n)
      node._1 = i
      node._2 = head
      head = node.asInstanceOf[Ptr[Byte]]
      collect()
      i += 1
    }
    show(head)
  }

  /** A list whose nodes point to other memory of their iteration. */
  @noinline def holders(): String = {
    var head: Ptr[Byte] = null
    var i = 1
    while (i <= 3) {
      val number = stackalloc[Int](256)
      !number = i
      val holder = stackalloc[Holder](64)
      holder._1 = number
      holder._2 = head
      head = holder.asInstanceOf[Ptr[Byte]]
      collect()
      i += 1
    }
    var out = ""
    while (head != null) {
      val holder = head.asInstanceOf[Ptr[Holder]]
      out += !holder._1
      head = holder._2
    }
    out
  }

  /** The pointer of the iteration before is chosen after the loop. */
  @noinline def exitMerge(flag: Boolean): Int = {
    var last: Ptr[Int] = null
    var i = 1
    while (true) {
      val q = last
      val p = stackalloc[Int](256)
      !p = i
      last = p
      if (i == 3) return read(if (flag) q else p)
      i += 1
    }
    0
  }

  @noinline def exitMergeDynamic(flag: Boolean, n: Int): Int = {
    var last: Ptr[Int] = null
    var i = 1
    while (true) {
      val q = last
      val p = stackalloc[Int](256 * n)
      !p = i
      last = p
      if (i == 3) return read(if (flag) q else p)
      i += 1
    }
    0
  }

  @noinline def first(): Int = {
    var first: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      if (first == null) first = p
      i += 1
    }
    read(first)
  }

  @noinline def getOrElse(): Int = {
    var first: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      first = Option(first).getOrElse(p)
      i += 1
    }
    read(first)
  }

  @noinline def tried(): Int = {
    var first: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      val t = Try(p).get
      if (first == null) first = t
      i += 1
    }
    read(first)
  }

  @noinline def throughObject(): Int = {
    var first: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      val k = new Plain(p)
      if (first == null) first = k.p
      i += 1
    }
    read(first)
  }

  @noinline def orElse(): Int = {
    var first: Option[Ptr[Int]] = None
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      first = first.orElse(Some(p))
      i += 1
    }
    read(first.get)
  }

  @noinline def struct(): Int = {
    var first: Node = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Node](64)
      p._1 = i
      if (first == null) first = !p
      i += 1
    }
    collect()
    first._1
  }

  @noinline def structField(): Int = {
    var first: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Node](64)
      p._1 = i
      if (first == null) first = p.at1
      i += 1
    }
    read(first)
  }

  @noinline def cArray(): Int = {
    var first: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[CArray[Int, Nat._4]](64)
      (!p)(2) = i
      if (first == null) first = p.at(2)
      i += 1
    }
    read(first)
  }

  /** A pointer loaded back from other memory of the same iteration. */
  @noinline def throughMemory(): Int = {
    var first: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      val h = stackalloc[Ptr[Int]](128)
      !h = p
      if (first == null) first = !h
      i += 1
    }
    read(first)
  }

  @noinline def firstHolder(): Int = {
    var first: Ptr[Ptr[Int]] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      val h = stackalloc[Ptr[Int]](128)
      !h = p
      if (first == null) first = h
      i += 1
    }
    collect()
    !(!first)
  }

  @noinline def tryCatch(): String = {
    var a: Ptr[Int] = null
    var out = ""
    var i = 1
    while (i <= 4) {
      val p = stackalloc[Int](256)
      !p = i
      try {
        if (i == 2) throw new RuntimeException("x")
        if (a == null) a = p
      } catch {
        case e: RuntimeException => a = p
      } finally out += read(a)
      i += 1
    }
    out
  }

  /** The pointer of the iteration before is read in a handler outside the loop. */
  @noinline def handler(): Int = {
    var last: Ptr[Int] = null
    var prev: Ptr[Int] = null
    try {
      var i = 1
      while (true) {
        prev = last
        val p = stackalloc[Int](256)
        !p = i
        last = p
        if (i == 3) throw new RuntimeException("x")
        i += 1
      }
      0
    } catch {
      case e: RuntimeException => read(prev)
    }
  }

  /** Only the handler continues the loop. */
  @noinline def retried(): String = {
    val all = new Array[Ptr[Int]](4)
    var n = 0
    while (true) {
      try {
        val p = stackalloc[Int](256)
        !p = n + 1
        all(n) = p
        n += 1
        if (n < 4) throw new RuntimeException("again")
        collect()
        return all.map(p => !p).mkString
      } catch {
        case e: RuntimeException => ()
      }
    }
    ""
  }

  @noinline def broken(flag: Boolean): Int = {
    val r: Ptr[Int] = boundary {
      var last: Ptr[Int] = null
      var i = 1
      while (true) {
        val q = last
        val p = stackalloc[Int](256)
        !p = i
        last = p
        if (i == 3) break(q)
        i += 1
      }
      null
    }
    read(r)
  }

  @noinline def matched(): String = {
    var a: Ptr[Int] = null
    var out = ""
    var i = 1
    while (i <= 4) {
      val p = stackalloc[Int](256)
      !p = i
      val q: Ptr[Int] = i % 3 match { case 0 => a; case 1 => p; case _ => if (a == null) p else a }
      out += read(q)
      a = q
      i += 1
    }
    out
  }

  inline def choose(inline c: Boolean, inline x: Ptr[Int], inline y: Ptr[Int]): Ptr[Int] = if (c) x else y

  @noinline def inlined(): Int = {
    var a: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      a = choose(a == null, p, a)
      i += 1
    }
    read(a)
  }

  @noinline def same(p: Ptr[Int], q: Ptr[Int]): Ptr[Int] = if (q == null) p else q

  @noinline def returned(): Int = {
    var a: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      a = same(p, a)
      i += 1
    }
    read(a)
  }

  @noinline def nested(): String = {
    var out = ""
    var keep: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      var j = 1
      while (j <= 3) {
        val p = stackalloc[Int](256)
        !p = i * 10 + j
        if (j == 2 && i == 1) keep = p
        j += 1
      }
      out += read(keep)
      i += 1
    }
    out
  }

  @noinline def afterLoop(flag: Boolean): Int = {
    var last: Ptr[Int] = null
    var prev: Ptr[Int] = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      prev = last
      last = p
      i += 1
    }
    read(if (flag) prev else last)
  }

  /** The memory is allocated in the condition of the loop. */
  @noinline def condition(flag: Boolean): Int = {
    var last: Ptr[Int] = null
    var result: Ptr[Int] = null
    var i = 1
    while ({
      val q = last
      val p = stackalloc[Int](256)
      !p = i
      last = p
      i += 1
      if (i == 4) { result = if (flag) q else p; false } else true
    }) ()
    read(result)
  }

  /** The pointers are only in other `stackalloc` memory, as for C's `argv`. */
  @noinline def argv(): String = {
    val all = stackalloc[Ptr[Int]](3)
    var i = 0
    while (i < 3) {
      all(i) = stackalloc[Int](256)
      !all(i) = i + 1
      i += 1
    }
    collect()
    s"${!all(0)}${!all(1)}${!all(2)}"
  }

  @noinline def array(): String = {
    val all = new Array[Ptr[Int]](3)
    var i = 0
    while (i < 3) {
      val p = stackalloc[Int](256)
      !p = i + 1
      all(i) = p
      i += 1
    }
    collect()
    all.map(p => !p).mkString
  }

  @noinline def plain(): Int = {
    var first: Plain = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      if (first == null) first = new Plain(p)
      i += 1
    }
    read(first.p)
  }

  @noinline def closure(): Int = {
    var first: () => Int = null
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      if (first == null) first = () => !p
      i += 1
    }
    collect()
    first()
  }

  @noinline def captured(): Int = {
    var first: Ptr[Int] = null
    def keep(p: Ptr[Int]): Unit = if (first == null) first = p
    var i = 1
    while (i <= 3) {
      val p = stackalloc[Int](256)
      !p = i
      keep(p)
      i += 1
    }
    read(first)
  }

  /** Only pointers to the end of the memory, of every other iteration: the sum 1 + … + 100. The
   *  memory spans several lines of the collector and fills, with an array's header, its size.
   */
  @noinline def ends(): Int = {
    val ends = new Array[Ptr[Int]](100)
    var i = 0
    while (i < 200) {
      val p = stackalloc[Int](252)
      p(126) = i / 2 + 1
      if (i % 2 == 0) ends(i / 2) = p + 252
      i += 1
    }
    collect()
    ends.map(end => end(-126)).sum
  }
}

/** Memory held only through a `CStruct`, a `CArray` or a raw pointer in an object. */
object Held {
  import stackallocs.{Node, collect}

  type Four = CArray[Int, Nat._4]

  final class Field[A](val value: A)

  final class Raw(val pointer: RawPtr)

  var made = 0

  def next(): Int = {
    made += 1
    made
  }

  def run(one: Int): Unit = {
    println(s"structs: ${structs()}")
    println(s"structs, dynamic count: ${structsDynamic(64 * one)}")
    println(s"C arrays: ${arrays()}")
    println(s"C arrays, dynamic count: ${arraysDynamic(64 * one)}")
    println(s"raw pointers: ${raws()}")
    println(s"raw pointers, dynamic count: ${rawsDynamic(256 * one)}")
  }

  /** The numbers, after a collection, of values that a loop makes by `fresh`: three held by an
   *  array, three by a list, then one each by an option, a field and a closure.
   */
  inline def held[A](inline fresh: A)(number: A => Int): String = {
    made = 0
    val array = new Array[Any](3)
    var list: List[A] = Nil
    var option: Option[A] = None
    var field: Field[A] = null
    var closure: () => Int = null
    var i = 0
    while (i < 12) {
      val a = fresh
      if (i < 3) array(i) = a
      else if (i < 6) list = a :: list
      else if (i == 6) option = Some(a)
      else if (i == 7) field = new Field(a)
      else if (i == 8) closure = () => number(a)
      i += 1
    }
    collect()
    val inArray = array.map(a => number(a.asInstanceOf[A])).mkString
    s"$inArray ${list.map(number).mkString} ${number(option.get)} ${number(field.value)} ${closure()}"
  }

  @noinline def structs(): String =
    held[Node] { val p = stackalloc[Node](64); p._1 = next(); !p }(_._1)

  @noinline def structsDynamic(n: Int): String =
    held[Node] { val p = stackalloc[Node](n); p._1 = next(); !p }(_._1)

  @noinline def arrays(): String =
    held[Four] { val p = stackalloc[Four](64); (!p)(2) = next(); !p }(a => a(2))

  @noinline def arraysDynamic(n: Int): String =
    held[Four] { val p = stackalloc[Four](n); (!p)(2) = next(); !p }(a => a(2))

  @noinline def raws(): String =
    held[Raw] { val p = stackalloc[Int](256); !p = next(); new Raw(toRawPtr(p)) }(r => !fromRawPtr[Int](r.pointer))

  @noinline def rawsDynamic(n: Int): String =
    held[Raw] { val p = stackalloc[Int](n); !p = next(); new Raw(toRawPtr(p)) }(r => !fromRawPtr[Int](r.pointer))
}

/** Loops that allocate 400 MB or more and keep no pointer to the memory, with the kinds of values
 *  made from it: the memory is released while they run.
 */
object Released {
  import stackallocs.{Node, small}

  val times = 100000

  final case class State(requests: Int, bytes: Long) {
    @noinline def handle(buf: Ptr[Byte], n: Int): State = State(requests + 1, bytes + n + buf(0))
  }

  def run(): Unit = {
    println(s"cursor: ${cursor()} $small")
    println(s"string: ${string()} $small")
    println(s"last string: ${lastString()} $small")
    println(s"lists: ${lists()} $small")
    println(s"state: ${state()} $small")
    println(s"option: ${option()} $small")
    println(s"builder: ${builder()} $small")
    println(s"exception: ${exception()} $small")
  }

  @noinline def fill(buf: Ptr[Byte]): Int = {
    buf(0) = 'G'.toByte
    buf(1) = ' '.toByte
    buf(2) = '/'.toByte
    3
  }

  @noinline def cursor(): Int = {
    var sum = 0
    var i = 0
    while (i < times) {
      val buf = stackalloc[Byte](4096)
      fill(buf)
      var at = buf
      while (!at != 0) {
        sum += 1
        at += 1
      }
      i += 1
    }
    sum
  }

  @noinline def string(): Int = {
    var sum = 0
    var i = 0
    while (i < times) {
      val buf = stackalloc[Byte](4096)
      fill(buf)
      val s = if (i % 2 == 0) fromCString(buf) else ""
      sum += s.length
      i += 1
    }
    sum
  }

  @noinline def lastString(): String = {
    var last = ""
    var i = 0
    while (i < times) {
      val buf = stackalloc[Byte](4096)
      fill(buf)
      last = fromCString(buf)
      i += 1
    }
    last
  }

  /** A list per iteration of the outer loop. */
  @noinline def lists(): Int = {
    var right = 0
    var i = 0
    while (i < times / 10) {
      var head: Ptr[Byte] = null
      var j = 0
      while (j < 10) {
        val node = stackalloc[Node](256)
        node._1 = j
        node._2 = head
        head = node.asInstanceOf[Ptr[Byte]]
        j += 1
      }
      if (Kept.show(head) == "9876543210") right += 1
      i += 1
    }
    right
  }

  @noinline def state(): State = {
    var s = State(0, 0)
    var i = 0
    while (i < times) {
      val buf = stackalloc[Byte](4096)
      s = s.handle(buf, fill(buf))
      i += 1
    }
    s
  }

  @noinline def header(buf: Ptr[Byte]): Option[String] = Some(fromCString(buf))

  @noinline def option(): String = {
    var host: Option[String] = None
    var i = 0
    while (i < times) {
      val buf = stackalloc[Byte](4096)
      fill(buf)
      if (host.isEmpty) host = header(buf)
      i += 1
    }
    host.get
  }

  @noinline def append(b: StringBuilder, buf: Ptr[Byte]): StringBuilder = b.append(buf(0).toChar)

  @noinline def builder(): Int = {
    var b = new StringBuilder
    var i = 0
    while (i < times) {
      val buf = stackalloc[Byte](4096)
      fill(buf)
      b = append(b, buf)
      i += 1
    }
    b.length
  }

  @noinline def check(buf: Ptr[Byte], i: Int): Unit =
    if (i % 1000 == 7) throw new RuntimeException(s"${buf(0).toChar}$i")

  @noinline def exception(): String = {
    var last: Throwable = null
    var i = 0
    while (i < times) {
      val buf = stackalloc[Byte](4096)
      fill(buf)
      try check(buf, i)
      catch { case e: RuntimeException => last = e }
      i += 1
    }
    last.getMessage
  }
}

@extern object Usage {
  def getrusage(who: CInt, usage: Ptr[Byte]): CInt = extern
}
