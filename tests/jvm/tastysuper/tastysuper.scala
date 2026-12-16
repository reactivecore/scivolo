import lib.*

trait Streaming extends Compressor[String]:
  override abstract def apply[R2 <: String](body: List[R2]): String =
    if body.isEmpty then "empty stream" else super.apply(body)

object GZipStreaming extends GZip[String] with Streaming

object Main:
  def main(args: Array[String]): Unit =
    println(GZipStreaming(Nil))
    println(GZipStreaming(List("a")))
