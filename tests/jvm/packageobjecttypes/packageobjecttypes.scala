import streamz.{Pipe, Stream}
import streamz2.Pipe as P2

object Main:
  def run(p: Pipe[List, Int, Int]): String = p(new Stream(List(1, 2))).items.mkString(" ")
  def main(args: Array[String]): Unit =
    println(run(Pipe.id[List, Int]))
    println(run(streamz.more.twice))
    val r: streamz.more.Rate = 3
    println(r)
    val f: P2[Int, Int] = streamz2.pipe
    println(f(1) + " " + P2.name)
    val g: streamz2.Pipe[String, Int] = _.length
    println(g("abc"))
