package macrolib

import scala.quoted.*

/** A macro whose implementation defines local enums, the first referring to the second defined
 *  after it, matches a union of the second's cases and applies a method to no type arguments. */
object ForwardEnums:
  inline def path(inline steps: String): String = ${ pathImpl('steps) }

  def pathImpl(steps: Expr[String])(using Quotes): Expr[String] =
    import quotes.reflect.*
    enum Tree:
      case Leaf()
      case Node(children: Seq[(Step, Tree)])
    enum Step:
      case Field(name: String)
      case Index(i: Int)
      case Call(name: String)
    def step(s: String): Step =
      if s.nonEmpty && s.forall(_.isDigit) then Step.Index(s.toInt)
      else if s.endsWith("()") then Step.Call(s)
      else Step.Field(s)
    val tree = Tree.Node(steps.valueOrAbort.split('.').toSeq.map(s => step(s) -> Tree.Leaf()))
    val kept = tree match
      case Tree.Node(children) => children.collect { case (s: (Step.Field | Step.Index), _) => s }
      case Tree.Leaf() => Nil
    val shown = kept.map {
      case Step.Field(n) => n
      case Step.Index(i) => s"[$i]"
      case other => other.toString
    }
    val text = Literal(StringConstant(shown.mkString("/") + " "))
    Select.unique(text, "trim").appliedToTypes(Nil).appliedToNone.asExprOf[String]
