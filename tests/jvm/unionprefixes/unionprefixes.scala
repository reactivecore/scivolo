object unionprefixes:
  def main(args: Array[String]): Unit =
    val readers = new unionlib.Readers:
      val other = new unionlib.Pickle[Int] {}
    println(readers.both(true).map(_.name))
    println(readers.inlined(false).map(_.name))
