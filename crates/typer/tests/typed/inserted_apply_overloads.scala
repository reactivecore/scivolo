package tags

final class QValue(val n: Int)
object QValue:
  val One: QValue = QValue(1000)

final case class LanguageTag(primaryTag: String, q: QValue = QValue.One, subTags: List[String] = Nil)

object LanguageTag:
  def apply(primaryTag: String, subTags: String*): LanguageTag =
    LanguageTag(primaryTag, QValue.One, subTags.toList)

object Main:
  def tag(main: String, sub: collection.Seq[String]): LanguageTag = LanguageTag(main, QValue.One, sub)
  def tags(parsed: List[(String, collection.Seq[String])]): List[LanguageTag] =
    parsed.map { case (main: String, sub: collection.Seq[String]) =>
      LanguageTag(main, QValue.One, sub)
    }
