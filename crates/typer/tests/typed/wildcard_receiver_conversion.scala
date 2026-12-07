import scala.language.implicitConversions

case class Setting[T](v: T)
class Rich[T](s: Setting[T]):
  def value: String = s"rich ${s.v}"
object Setting:
  given [T]: Conversion[Setting[T], Rich[T]] = Rich(_)

def converted(s: Setting[?]): Any = s.value
def typed(s: Setting[?]): String = s.value
def exact(s: Setting[Int]): Any = s.value
