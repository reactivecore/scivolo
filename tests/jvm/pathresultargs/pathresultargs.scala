/** Calls with a path-dependent result as arguments of generic methods. */
trait Backend[S] { type BinaryStream; type Pipe[A]; val empty: Option[BinaryStream] = None }
case class Endpoint[I, O](show: String) { def in[J](j: J): Endpoint[(I, J), O] = Endpoint(show + j) }
trait Codec[T] { def n: String }
trait Low { given any: [T] => Codec[T] = new Codec[T] { def n = "any" } }
object Codec extends Low {
  given str: Codec[String] = new Codec[String] { def n = "str" }
  given list: [T] => (c: Codec[T]) => Codec[List[T]] = new Codec[List[T]] { def n = "list " + c.n }
}
def inOut[S](s: Backend[S]): Endpoint[s.BinaryStream, s.BinaryStream] = Endpoint("e")
def pipe[S](s: Backend[S]): Endpoint[s.Pipe[Int], s.BinaryStream] = Endpoint("p")
def plain(s: Backend[?]): Endpoint[s.BinaryStream, Int] = Endpoint("q")
def send[I, O](e: Endpoint[I, O], args: I): Option[O] = Some(args.asInstanceOf[O])
def sendT[I, O](e: Endpoint[I, O], args: I)(using t: scala.reflect.ClassTag[I]): String = t.toString
def sendC[I, O](e: Endpoint[I, O], args: I)(using c: Codec[I]): String = c.n + " " + args
def sendO[I, O](e: Endpoint[I, O])(using c: Codec[O]): String = c.n
def rev[I, O](args: I, e: Endpoint[I, O]): Option[O] = Some(args.asInstanceOf[O])
def fun[I, O](e: Endpoint[I, O], f: I => String): String = f(null.asInstanceOf[I])
def ov[I, O](e: Endpoint[I, O], args: I, x: Int): String = "ov int"
def ov[I, O](e: Endpoint[I, O], args: Any, x: String): String = "ov string"
object streams extends Backend[Any] { type BinaryStream = String; type Pipe[A] = List[A] }
class Str extends Backend[Int] { type BinaryStream = List[Int]; type Pipe[A] = A => A }
trait Mod[S] {
  val streams: Backend[S]
  def value: streams.BinaryStream
  def a: Option[streams.BinaryStream] = send(inOut(streams), value)
  def b: String = sendC(inOut(streams), value)
  def c: Option[streams.BinaryStream] = rev(value, inOut(streams))
}
object M extends Mod[Any] { val streams: Backend[Any] { type BinaryStream = Int } = new Backend[Any] { type BinaryStream = Int; type Pipe[A] = A }; def value = 7 }
object nested { object inner extends Backend[Any] { type BinaryStream = String; type Pipe[A] = Option[A] } }
@main def pathresultargs(): Unit = {
  println(send(inOut(streams), "kiwi"))
  println(sendT(inOut(streams), "kiwi"))
  println(sendC(inOut(streams), "kiwi"))
  println(sendO(inOut(streams)))
  println(sendC(inOut(streams).in(1), ("k", 1)))
  println(rev("kiwi", inOut(streams)))
  println(send(pipe(streams), List(1, 2)))
  println(sendC(pipe(streams), List(1, 2)))
  println(sendT(pipe(streams), List(1, 2)))
  println(sendT(plain(streams), "x"))
  println(fun(inOut(streams), s => if s == null then "null" else s.length.toString))
  println(ov(inOut(streams), "x", 1) + ov(inOut(streams), 1, "x"))
  val str = Str()
  println(send(inOut(str), List(1)))
  println(sendC(inOut(str), List(1)))
  println(sendT(inOut(str), Nil))
  println(send(pipe(str), x => x + 1).isDefined)
  println(M.a); println(M.b); println(M.c)
  println(send(inOut(M.streams), 5))
  println(sendT(inOut(M.streams), 5))
  println(sendC(inOut(nested.inner), "n"))
  val r = send(inOut(streams), "len")
  println(r.map(_.length))
  println(send(inOut(new Str), List(3)))
  def loc(s: Str) = sendC(inOut(s), List(4)) + send(inOut(s), List(5)).map(_.sum)
  println(loc(str))
}
