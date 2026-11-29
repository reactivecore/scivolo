// Lazy values of local objects: their VarHandle fields in the object's class, their accessors in
// the class named as it without the trailing `$`.
object localobjectlazy {
  def f: Int = {
    object T { lazy val x = 1 }
    T.x
  }

  def main(args: Array[String]): Unit = println(f)
}
