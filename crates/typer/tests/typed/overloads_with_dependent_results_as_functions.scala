class Term(val n: Int)

object Check:
  def valid(terms: List[Term]): terms.type =
    terms.foreach(valid)
    terms
  def valid(termOpt: Option[Term]): termOpt.type =
    termOpt.foreach(valid)
    termOpt
  def valid(term: Term): term.type = term
