class Headers(val headers: List[Header.Raw])
object Headers:
  def apply(headers: Header.ToRaw*): Headers = new Headers(headers.toList.flatMap(_.values))
  def apply(headers: List[Header.Raw]): Headers = new Headers(headers)

object Header:
  case class Raw(name: String)
  sealed trait ToRaw:
    def values: List[Raw]
  object ToRaw:
    trait Primitive
    implicit def identityToRaw(h: Header.ToRaw): Header.ToRaw & Primitive =
      new ToRaw with Primitive { val values = h.values }
    implicit def rawToRaw(h: Header.Raw): Header.ToRaw & Primitive =
      new ToRaw with Primitive { val values = List(h) }
    implicit def seqToRaw[H](h: collection.Seq[H])(implicit convert: H => ToRaw & Primitive): Header.ToRaw =
      new ToRaw { val values = Raw("seq") :: h.toList.flatMap(x => convert(x).values) }
