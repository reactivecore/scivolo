object Header:
  sealed trait ToRaw:
    def values: List[String]

  object ToRaw:
    trait Primitive

    implicit def identityToRaw(h: ToRaw): ToRaw with Primitive = new ToRaw with Primitive:
      val values: List[String] = h.values

    implicit def scalaCollectionSeqToRaw[H](h: collection.Seq[H])(implicit convert: H => ToRaw with Primitive): ToRaw =
      new ToRaw:
        val values = h.toList.flatMap(convert(_).values)

    def one(s: String): ToRaw = new ToRaw:
      val values = List(s)

object Main:
  def put(in: Header.ToRaw*): List[String] = List("x") ++ in.values
  def main(args: Array[String]): Unit = println(put(Header.ToRaw.one("a"), Header.ToRaw.one("b")))
