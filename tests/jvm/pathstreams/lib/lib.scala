package lib

trait Streams[S]:
  type BinaryStream
  type BoundedStream <: AnyRef
case class Endpoint[I, O, -R](show: String)

object Streaming:
  def inOut[S](s: Streams[S]): Endpoint[s.BinaryStream, s.BinaryStream, S] = Endpoint("e")
  def bounded[S](s: Streams[S]): Endpoint[s.BoundedStream, s.BoundedStream, S] = Endpoint("b")
