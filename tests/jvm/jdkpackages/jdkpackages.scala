import lib.Times

def same[A, B](a: A, b: B)(using CanEqual[A, B]): Boolean = a == b

object jdkpackages:
  def main(args: Array[String]): Unit =
    println(same(Times.seen, Some(Times.make(1))))
    println(same(Times.seen, None))
