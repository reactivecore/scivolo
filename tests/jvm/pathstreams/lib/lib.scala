package lib

trait Streams[S]:
  type BinaryStream
case class Endpoint[I, O, -R](show: String)

object Streaming:
  def inOut[S](s: Streams[S]): Endpoint[s.BinaryStream, s.BinaryStream, S] = Endpoint("e")
