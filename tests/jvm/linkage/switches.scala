package switches

import java.lang.Character.*

object JavaConstants:
  def byteType(ch: Char): Boolean = getType(ch).toByte match
    case COMBINING_SPACING_MARK | ENCLOSING_MARK | NON_SPACING_MARK | MODIFIER_LETTER | DECIMAL_DIGIT_NUMBER => true
    case _ => false

  def intType(ch: Char): Boolean = getType(ch) match
    case UPPERCASE_LETTER | LOWERCASE_LETTER | OTHER_LETTER | TITLECASE_LETTER | LETTER_NUMBER => true
    case _ => false
