type Ref[X, Y] = List[X] { def head: Y }

trait Box {
  def num: Int
  def opt: Option[Any]
  def put(x: Int): Int
  def poly[A](x: A): Int
  def str: String
  val v: Int
  def arr: Array[Int]
  def list: List[Int]
}
class IntBox extends Box {
  def num = 8
  def opt: Option[Any] = Some(1)
  def put(x: Int): Int = x + 1
  def poly[A](x: A): Int = 5
  def str = "s"
  val v = 9
  def arr = Array(1)
  def list = List(1)
}
trait Tag { def tag: String }

object Test {
  def attempt(name: String)(x: => Any): Unit =
    try println(name + " " + x)
    catch { case e: Throwable => println(name + " " + e.getClass.getName) }

  type B1 = Box { def num: String }
  type B2 = Box { def num: Any }
  type B3 = Box { def num: Long }
  type B4 = Box { def put(x: Int): String }
  type B5 = Box { def poly[A](x: A): String }
  type B6 = Box { def str: Tag }
  type B7 = Box { val v: String }
  type B8 = Box { def list: List[String] }
  type B9 = Box { def opt: Iterable[Any] }
  type B10 = Box { def num: AnyVal }
  type B11 = Box { def arr: Array[String] }

  def box[T]: T = (new IntBox).asInstanceOf[T]
  def generic[T](b: Box { def num: T }): T = b.num
  def same[T <: Int](b: Box { def num: T }): Int = b.num
  def head(r: Ref[Any, Int]): Any = r.head
  def headInt(r: Ref[Any, Int]): Int = r.head + 1

  def main(args: Array[String]): Unit = {
    attempt("int")(box[B1].num + 1)
    attempt("string")(box[B1].num.length)
    attempt("any")(box[B2].num)
    attempt("anyval")(box[B10].num)
    attempt("long")(box[B3].num)
    attempt("longAsLong") { val l: Long = box[B3].num; l }
    attempt("put")(box[B4].put(1))
    attempt("putInt")(box[B4].put(1) + 1)
    attempt("putString") { val s: String = box[B4].put(1); s }
    attempt("poly")(box[B5].poly("a"))
    attempt("polyString")(box[B5].poly("a").length)
    attempt("tag")(box[B6].str)
    attempt("tagLength")(box[B6].str.length)
    attempt("tagTag")(box[B6].str.tag)
    attempt("val")(box[B7].v)
    attempt("valString") { val s: String = box[B7].v; s }
    attempt("list")(box[B8].list)
    attempt("listHead") { val s: String = box[B8].list.head; s }
    attempt("listInt") { val s: Int = box[B8].list.head; s }
    attempt("opt")(box[B9].opt.size)
    attempt("arr")(box[B11].arr.length)
    attempt("generic")(generic[Int](box))
    attempt("genericString")(generic[String](box).length)
    attempt("same")(same[Int](box))
    val b = box[B1]
    import b.num
    attempt("imported")(num)
    val f = () => b.num
    attempt("closure")(f())
    val g = box[B4].put
    attempt("eta")(g(2))
    attempt("head")(head(List[Any]("a").asInstanceOf[Ref[Any, Int]]))
    attempt("headInt")(headInt(List[Any](1).asInstanceOf[Ref[Any, Int]]))
    attempt("headString")(headInt(List[Any]("a").asInstanceOf[Ref[Any, Int]]))
  }
}
