import lib.*

trait Tests[S]:
  val streams: Streams[S]
  def send[I, O](e: Endpoint[I, O, S], args: I, scheme: String = "http"): Option[O] =
    Some(args.asInstanceOf[O])
  def mkStream(s: String): streams.BinaryStream
  def run(): Unit = println(send(Streaming.inOut(streams), mkStream("mango")))

object Main extends Tests[Any]:
  object streams extends Streams[Any]:
    type BinaryStream = String
  def mkStream(s: String) = s
  def main(args: Array[String]): Unit = run()
