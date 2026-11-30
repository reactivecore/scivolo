trait LocalNamesMeta { def value(name: String): String }

object localclassnames {
  def meta(v: String): LocalNamesMeta = new LocalNamesMeta {
    def value(name: String): String = {
      class Inner { def both: String = v + "/" + name }
      val i = new Inner
      s"${i.both} ${i.getClass.getSimpleName} ${i.getClass.isAnonymousClass} ${getClass.isAnonymousClass}"
    }
  }

  def main(args: Array[String]): Unit = println(meta("v").value("n"))
}
