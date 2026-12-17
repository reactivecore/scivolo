import lib.*

trait Tests[S]:
  val streams: Streams[S]
  def send[I, O](e: Endpoint[I, O, S], args: I, scheme: String = "http"): Option[O] =
    Some(args.asInstanceOf[O])
  def mkStream(s: String): streams.BinaryStream
  def mkBounded(s: String): streams.BoundedStream
  def run(): Unit =
    println(send(Streaming.inOut(streams), mkStream("mango")))
    val r = send(Streaming.bounded(streams), mkBounded("plum"))
    val o: Option[streams.BoundedStream] = r
    println(o)

object Main extends Tests[Any]:
  object streams extends Streams[Any]:
    type BinaryStream = String
    type BoundedStream = String
  def mkStream(s: String) = s
  def mkBounded(s: String) = s
  def direct(): Unit =
    val r = send(Streaming.bounded(streams), "kiwi")
    val s: Option[String] = r
    println(s.map(_.length))
  def main(args: Array[String]): Unit =
    run()
    direct()
