trait W { def w: String }
trait TP { def writer: W }

object lazyclassvalues:
  def main(args: Array[String]): Unit =
    val schema = "s" + args.length
    val kids = List("k")
    val tp = new TP {
      lazy val writer: W = {
        def kidsProxy: List[String] = kids
        lazy val writer: W = new W { val sp = schema; def w = sp + kidsProxy.head }
        writer
      }
    }
    println(tp.writer.w)
