trait Validator[T]
case class Schema[T](
    elems: List[T],
    description: Option[String] = None,
    default: Option[(T, Option[Any])] = None,
    validator: Validator[T] = null
)

object wildcardcopies:
  def get: Schema[?] = Schema(List(1), Some("a"))
  def inferred = get.copy(description = None)
  def given_ : Schema[?] = get.copy(description = Some("b"))
  def nested(s: Schema[?]): Option[Schema[?]] = Some(s).map(x => identity(get).copy(description = x.description))

  def stripped(s: Schema[?], strip: Boolean): Schema[?] =
    var result = s
    if strip then result = result.copy(description = None)
    result = result.copy(default = None)
    result

  def reassigned(other: Schema[?]): List[List[Any]] =
    var copied = get.copy(description = None)
    val first = copied.elems
    copied = other.copy(description = None)
    List(first, copied.elems)

  def main(args: Array[String]): Unit =
    println(inferred)
    println(given_)
    println(nested(inferred))
    println(stripped(get, true))
    println(stripped(get, false))
    println(reassigned(Schema(List("s"))))
