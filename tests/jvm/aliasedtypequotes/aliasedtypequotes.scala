import scala.quoted.*

trait AliasedQuoteHelper {
  type Opts
  def optsTpe: Type[Opts]
}

object AliasedQuoteImpl {
  def helper[OptsT: Type](using Quotes): AliasedQuoteHelper = new AliasedQuoteHelper {
    type Opts = OptsT
    val optsTpe = Type.of[Opts]
  }
}

object aliasedtypequotes {
  def main(args: Array[String]): Unit = println("aliased type quotes")
}
