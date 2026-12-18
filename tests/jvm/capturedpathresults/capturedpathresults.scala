package capturedpathresults

trait Streams[S] { type BinaryStream }
class Endpoint[I, O](val name: String)

object capturedpathresults {
  def inOut[S](s: Streams[S]): Endpoint[s.BinaryStream, s.BinaryStream] = Endpoint("echo")
  def serve[I, O](e: Endpoint[I, O])(fn: I => Either[Unit, O]): I => String =
    i => e.name + " " + fn(i)

  def tests[S](streams: Streams[? >: S])(in: streams.BinaryStream): String =
    serve(inOut(streams))((s: streams.BinaryStream) => Right(s))(in)

  def main(args: Array[String]): Unit = {
    val strings = new Streams[Any] { type BinaryStream = String }
    println(tests[Int](strings)("pen"))
  }
}
