package importedaliases

abstract class TokensCommon {
  type Token = Int
  inline val IDENTIFIER = 10
  def lastKeywordStart: Int = 100
}

object JavaTokens extends TokensCommon
