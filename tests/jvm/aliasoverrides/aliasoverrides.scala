import streamz.{Pipe, Stream}
import caps.{Fs2Streams, Streams}

trait Body[F[_], S]:
  val streams: Streams[S]
  def compile(pipe: streams.Pipe[Option[?], Int]): String
class Fs2Body[F[_]] extends Body[F, Fs2Streams[F]]:
  override val streams: Fs2Streams[F] = Fs2Streams[F]
  override def compile(pipe: Pipe[F, Option[?], Int]): String =
    pipe(new Stream(List(Some(1), None))).items.mkString("compiled ", " ", "")
object Main:
  def main(args: Array[String]): Unit =
    println(new Fs2Body[List].compile(_.map(_.size)))
