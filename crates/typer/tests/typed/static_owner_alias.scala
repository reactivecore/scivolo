object tokens extends Enumeration {
  type Token = Value
  val BAD = Value("<bad>")
  val IDENT = Value("ident")
}

object Test {
  import tokens.*
  val reserved: Option[Token] = None
  def pick(b: Boolean) =
    if (b) {
      reserved match {
        case None => IDENT
        case Some(tk) => tk
      }
    } else BAD
}
