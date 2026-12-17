import scala.scalanative.unsafe.*

object Init {
  println("Init")
  @exported("scivolo_init_value") def value(): CInt = 9
}

object exports {
  var counter: CInt = 1
  @exported("scivolo_twice") def twice(x: CInt): CInt = x * 2
  @exported def thrice(x: CInt): CInt = x * 3
  @exported def add_counter(x: CInt): Unit = counter += x

  @extern object c {
    @name("scivolo_twice") def again(x: CInt): CInt = extern
    def scivolo_call(x: CInt): CInt = extern
    @blocking def scivolo_call_on_thread(x: CInt): CInt = extern
  }

  def main(args: Array[String]): Unit = {
    if (args.nonEmpty) println(Init)
    println(c.again(21))
    println(c.scivolo_call(5))
    println(counter)
    val t = new Thread(() => ())
    t.start()
    t.join()
    println(c.scivolo_call_on_thread(4))
  }
}
