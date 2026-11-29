package legacy

import scala.quoted.*

object Holder7:
  given Foo with
    def n = 7

object InClass:
  given Foo with
    def n = 3
  def f = Pick.m

object Shadowed:
  given g: Foo with
    def n = 9
  def f =
    val g = 1
    Pick.m + g

case class SubFoo(n: Int) extends Foo

object Contested:
  def ambiguous =
    given a: Foo with
      def n = 1
    given b: Foo with
      def n = 2
    Pick.m
  def prioritized =
    given Foo with
      def n = 91
    given SubFoo = SubFoo(92)
    Pick.m

object Contexts:
  def local =
    given Foo with
      def n = 5
    Pick.m
  def imported =
    import Holder7.given
    Pick.m
  def param(using f: Foo) = Pick.m
  def listed[T: Type](using Quotes): String = Type.show[List[T]](using Types.listOf[T])
  def none = Pick.m
  def matched(x: Option[Foo]) = x match
    case Some(given Foo) => Pick.m
    case None => 0
  def all: String =
    val found = List(local, imported, param(using Holder7.given_Foo), none, InClass.f, Shadowed.f)
    (found :+ matched(Some(Holder7.given_Foo)) :+ Contested.ambiguous :+ Contested.prioritized).mkString(",")
