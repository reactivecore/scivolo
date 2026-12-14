object nestedscopes:
  def main(args: Array[String]): Unit =
    val headers: Seq[Header.ToRaw] = Seq(Header.Raw("a"), Header.Raw("b"))
    println(Headers(headers).headers)
