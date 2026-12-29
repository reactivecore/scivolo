/** A trait with an abstract class as parent whose type argument is the trait, beside an object of the same name (#1621). */
abstract class Streams[S] { this: S =>
  type BinaryStream
  def name: String = "streams"
}
class Body[T, R](val r: String)
class Base { def id(s: String): String = s }
class Holder extends Base with Ext {
  trait TestStreams extends Streams[TestStreams] {
    override type BinaryStream = Vector[Byte]
  }
  object TestStreams extends TestStreams
  def body[S](s: Streams[S]): Body[s.BinaryStream, S] = new Body(s.name)
  val v: Body[Vector[Byte], TestStreams] = body(TestStreams)
}
trait Ext { self: Holder => def ext: String = id(v.r) }
@main def objectparents(): Unit = {
  val h = new Holder
  println(h.ext)
  println(h.TestStreams.isInstanceOf[Streams[?]])
  println(classOf[h.TestStreams].isInterface)
}
