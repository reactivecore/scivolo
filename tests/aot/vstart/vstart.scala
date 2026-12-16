// 32 virtual threads that start together, allocate, sleep, yield, throw and park: a stress
// program for the construction of the runtime's objects (`just aot-stress vstart 2500 4M 12`).
import java.util.concurrent.locks.LockSupport

def build(n: Int): List[Int] =
  var list: List[Int] = Nil
  for i <- 0 until n do list = i :: list
  list

@main def vstart(): Unit =
  val threads = Array.tabulate(32)(id =>
    Thread.ofVirtual().start { () =>
      for round <- 0 until 3 do
        build(500)
        if round % 2 == 0 then Thread.sleep(1) else Thread.`yield`()
        try throw new IllegalStateException(s"$id")
        catch case _: IllegalStateException => ()
        LockSupport.parkNanos(1000)
    })
  threads.foreach(_.join())
  println("done")
