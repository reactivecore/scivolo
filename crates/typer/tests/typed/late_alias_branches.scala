trait PreDenot:
  type Result <: PreDenot
  def seenFrom(pre: String): Result = computeSeenFrom(pre)
  protected def computeSeenFrom(pre: String): Result

abstract class LateIf extends PreDenot:
  def thenThis(site: String) =
    val c = if site == "" then this else seenFrom(site)
    c
  type Result = LateIf

abstract class LateMatch extends PreDenot:
  def thenThis(site: String) =
    val c = site match
      case "" => this
      case _ => seenFrom(site)
    c
  type Result = LateMatch

abstract class LateTry extends PreDenot:
  def thenThis(site: String) =
    val c =
      try this
      catch case _: Exception => seenFrom(site)
    c
  type Result = LateTry
