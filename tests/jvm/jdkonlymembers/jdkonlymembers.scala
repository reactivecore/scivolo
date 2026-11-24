import scala.compiletime.testing.typeCheckErrors

object jdkonlymembers:
  def main(args: Array[String]): Unit =
    println(typeCheckErrors("new java.util.Date(5L).milliseconds"))
    println(typeCheckErrors("val d = new java.util.Date(5L); d.milliseconds"))
    println(typeCheckErrors("new java.util.concurrent.ArrayBlockingQueue[Int](2).capacity"))
    println(typeCheckErrors("new java.util.concurrent.locks.ReentrantReadWriteLock(true).fair"))
    println(new java.util.Date(5L).getTime())
