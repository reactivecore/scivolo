class Gen[A](val a: A) extends AnyVal

class Base[T <: Nothing | Int]:
  def m(t: T): T = t
  def arr(a: Array[T]): Array[T] = a
  def g(x: Gen[T]): Gen[T] = x

class Sub extends Base[Int]:
  override def m(t: Int): Int = t + 1
  override def arr(a: Array[Int]): Array[Int] = a.map(_ + 1)
  override def g(x: Gen[Int]): Gen[Int] = Gen(x.a + 1)

trait Tr[T <: Nothing | Int]:
  def g(x: Gen[T]): Gen[T]

class Impl extends Tr[Int]:
  def g(x: Gen[Int]): Gen[Int] = Gen(x.a * 2)

object Test:
  def plain[T <: Nothing | Int](t: T): T = t
  def chain[U <: Nothing | Int, T <: U](t: T): T = t
  def arr[T <: Nothing | Int](a: Array[T]): Array[T] = a
  def gen[T <: Nothing | Int](g: Gen[T]): Gen[T] = g
  def genChain[U <: Nothing | Int, T <: U](g: Gen[T]): Gen[T] = g
  def genNested(g: Gen[(Nothing | Nothing) | Int]): Gen[(Nothing | Nothing) | Int] = g
  def genArr[T <: Nothing | Int](g: Gen[Array[T]]): Gen[Array[T]] = g

  def run(): Unit =
    println(plain(1))
    println(chain(2))
    println(arr(Array(3)).toList)
    println(gen(Gen(4)).a)
    println(genChain(Gen(5)).a)
    println(genNested(Gen(6)).a)
    println(genArr(Gen(Array(7))).a.toList)
    val b: Base[Int] = Sub()
    println(b.m(8))
    println(b.arr(Array(9)).toList)
    println(b.g(Gen(10)).a)
    val t: Tr[Int] = Impl()
    println(t.g(Gen(11)).a)

@main def nothingunionbounds(): Unit = Test.run()
