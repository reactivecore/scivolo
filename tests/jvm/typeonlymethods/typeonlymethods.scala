object F:
  def i[A]: Int = 7
  def l[A]: Long = 1L << 40
  def d[A]: Double = 2.5
  def f[A]: Float = 1.5f
  def s[A]: Short = 3
  def b[A]: Byte = -4
  def c[A]: Char = 'x'
  def z[A]: Boolean = true
  def u[A]: Unit = print("u ")
  def str[A]: String = "str"
  def one[A]: 1 = 1
  def same[A](a: => A): A = a
  def made[A](using a: A): A = a

class Meters(val n: Int) extends AnyVal:
  def plus(o: Meters): Meters = Meters(n + o.n)

trait Source[T]:
  def next[A]: T
object Ints extends Source[Int]:
  def next[A]: Int = 11
object Chars extends Source[Char]:
  def next[A]: Char = 'q'

trait Empty[X]:
  def value: X
given Empty[Int]:
  def value = 21
given Empty[Char]:
  def value = 'g'
given Empty[Meters]:
  def value = Meters(5)

object G:
  def meters[A]: Meters = Meters(3)
  def cast[A]: A = 5.asInstanceOf[A]
  def union[A]: Int | Char = 'u'
  def both[A]: Int & Matchable = 8
  def empty[A](using e: Empty[A]): A = e.value
  inline def inl[A]: Int = F.i[A]
  opaque type Id = Int
  def id[A]: Id = 12
  extension (i: Id) def raw[A]: Int = i
  var count = 0
  def step[A]: Int = { count += 1; count }

extension (x: Int)
  def ext[A]: Int = x + 1
  def extc[A]: Char = (x + 'a').toChar
  def extz[A]: Boolean = x > 1
  def extl[A]: Long = x.toLong << 33

def arithmetic(): Unit =
  println(F.i[Int] + 1)
  println(1 + F.i[Int])
  println(F.i[Int] - F.l[Int])
  println(F.l[Int] * F.i[Int])
  println(F.i[Int] / F.d[Int])
  println(F.f[Int] % 1)
  println(F.s[Int] + F.b[Int])
  println(F.c[Int] + 1)
  println(F.c[Int] + "s")
  println("s" + F.c[Int])
  println(s"${F.c[Int]}${F.i[Int]}${F.z[Int]}")
  println(F.i[Int] << F.l[Int])
  println(F.l[Int] >>> 3)
  println(F.b[Int] >> 1)
  println((F.i[Int] & 3, F.i[Int] | 8, F.i[Int] ^ 1))
  println((-F.i[Int], ~F.i[Int], +F.b[Int], -F.d[Int], !F.z[Int]))
  println(F.one[Int] + 1)

def comparisons(): Unit =
  println((F.i[Int] < 8, F.i[Int] <= 6, F.d[Int] > 2, F.c[Int] >= 'x'))
  println((F.i[Int] == 7, F.i[Int] != 7L, F.c[Int] == 'x', F.c[Int] == 120, F.d[Int] == F.f[Int]))
  println((F.z[Int] == true, F.z[Int] && F.i[Int] == 7, F.z[Int] || false, F.z[Int] & false, F.z[Int] ^ true))
  println(if F.z[Int] then "then" else "else")
  println(if !F.z[Int] then "then" else "else")
  var n = 0
  while F.i[Int] > n do n += 1
  println(n)
  println(F.c[Int] match
    case 'x' => "matched"
    case _ => "other")
  println(F.i[Int] match
    case 7 => "seven"
    case _ => "other")

def conversions(): Unit =
  println((F.i[Int].toLong, F.i[Int].toDouble, F.i[Int].toChar.toInt, F.i[Int].toByte, F.i[Int].toString))
  println((F.l[Int].toInt, F.l[Int].toFloat, F.d[Int].toInt, F.f[Int].toLong, F.c[Int].toInt, F.b[Int].toChar.toInt))
  println((F.i[Int].hashCode, F.c[Int].##, F.i[Int].equals(7), F.z[Int].toString))
  println((F.i[Int].getClass, F.c[Int].getClass))
  val widened: Long = F.i[Int]
  val double: Double = F.c[Int]
  val any: Any = F.c[Int]
  println((widened, double, any, F.i[Int].isInstanceOf[Int], F.c[Int].asInstanceOf[Int]))
  println(F.i[Int]: Long)

def extensions(): Unit =
  println(1.ext[Int] + 1)
  println(1.ext[Int].toLong)
  println((1.extc[Int], 1.extc[Int] + 1, 1.extc[Int].toInt, 2.extz[Int] && true, !2.extz[Int]))
  println(1.extl[Int] + 1.ext[Int])
  println(1.ext[Int].ext[Int] * 2)
  println(G.raw(G.id[Int])[Int] + 1)

def generics(): Unit =
  val src: Source[Int] = Ints
  val chars: Source[Char] = Chars
  println((src.next[Int] + 1, Ints.next[Int] + 1, chars.next[Int] + 1, chars.next[Int], Chars.next[Int].toInt))
  println((src.next[Int].toLong, chars.next[Int] == 'q', chars.next[Int].toString))
  println(G.meters[Int].n + 1)
  println(G.meters[Int].plus(G.meters[Int]).n)
  println(G.cast[Int] + 1)
  println(G.cast[Int].toLong)
  println((G.union[Int], G.union[Int] == 'u'))
  println(G.both[Int] + 1)
  println((G.empty[Int] + 1, G.empty[Char], G.empty[Char] + 1, G.empty[Meters].n + 1))
  println(G.inl[Int] + G.inl[Int].toLong)
  println((G.step[Int] + G.step[Int] * 10, G.count))
  println((F.same(F.i[Int]) + 1, F.same(F.c[Int])))
  println(List(1, 2).map(_ + F.i[Int]).sum)
  println(Array(F.i[Int], F.c[Int].toInt).toList)
  val arr = Array(1, 2, 3)
  arr(F.one[Int]) += F.i[Int]
  println(arr.toList)
  println({ val x = 1; F }.i[Int] + 1)
  println((F.str[Int] + F.str[Int], F.str[Int].length, F.str[Int] == "str"))
  println(F.u[Int])

class Box[T](val value: T) extends AnyVal
class Opened[T](val value: T)

object R:
  def arr[A]: Array[A] = Array(4, 5).asInstanceOf[Array[A]]
  def ints[A]: Array[Int] = Array(6, 7)
  def fun[A]: Int => Int = _ + 1
  def box[A]: Box[A] = Box(8.asInstanceOf[A])
  def intBox[A]: Box[Int] = Box(9)
  def opened[A]: Opened[A] = Opened('o'.asInstanceOf[A])
  def self[A]: this.type = this
  def nul[A]: Null = null
  def fail[A]: Nothing = throw IllegalStateException("fail")
  def boxed[A]: Integer = 10
  def pair[A]: (Int, Char) = (11, 'p')
  def option[A]: Option[A] = Some(12.asInstanceOf[A])
  lazy val lazily = 13
  def through[A]: lazily.type = lazily

def references(): Unit =
  println((R.arr[Int](0) + 1, R.arr[Int].length + 1, R.ints[Any](1).toLong, R.ints[Any].length.toDouble))
  R.ints[Any](0) = R.ints[Any](1)
  println((R.fun[Any](3) + 1, R.fun[Any].apply(3).toLong))
  println((R.box[Int].value + 1, R.box[Int].value.toLong, R.intBox[Any].value + 1, R.intBox[Any].value.toChar.toInt))
  println((R.opened[Char].value + 1, R.opened[Char].value.toInt, R.opened[Char].value))
  println((R.self[Int].self[Any].boxed[Any] + 1, R.boxed[Any].toLong, R.nul[Any] == null))
  println((R.pair[Any]._1 + 1, R.pair[Any]._2.toInt, R.option[Int].get + 1, R.through[Any] + 1))
  println(try 1 + (R.fail[Any]: Int) catch case e: IllegalStateException => e.getMessage)
  println(try if R.fail[Any] then 1 else 2 catch case e: IllegalStateException => e.getMessage)
  println((List.empty[Int].length + 1, Option.empty[Int].isEmpty && true))

def top[A]: Int = 14
def topc[A]: Char = 't'

def imported(): Unit =
  import F.{c, i, z}
  println((i[Int] + 1, 1 + i[Int], i[Int].toLong, c[Int] + 1, c[Int].toInt, !z[Int], i[Int] == 7))
  println((top[Int] + 1, top[Int].toDouble, topc[Int] + 1, topc[Int].toLong, topc[Int]))
  println((summon[Int =:= Int] != null, summon[Int =:= Int](3) + 1, summon[Int <:< Any] eq null))

def nested[B](): Unit =
  def local[A]: Int = 4
  def captured[A]: Char = (F.c[A] + local[B]).toChar
  println((local[B] + 1, local[Int].toLong, captured[B], captured[Int] + 1))

@main def typeonlymethods(): Unit =
  arithmetic()
  comparisons()
  conversions()
  extensions()
  generics()
  references()
  imported()
  nested[String]()
