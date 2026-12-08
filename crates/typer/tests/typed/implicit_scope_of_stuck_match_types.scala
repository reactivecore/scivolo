trait TC[A]:
  def name: String
trait TA[A]
trait TB[A]

trait A
object A:
  given [T]: TA[T] with {}

trait B
object B:
  given [X]: TC[K[X]] with
    def name = "from B"
  given [T]: TB[T] with {}

type M[X] = X match
  case Int => String

object M:
  given [X]: TC[M[X]] with
    def name = "from M"

type N[X] = M[X]

type K[X] = X match
  case B => String

object O:
  type L[X] = X match
    case Int => Long
  object L:
    given [X]: TC[L[X]] with
      def name = "from O.L"

object StuckMatchTypes:
  def viaCompanion[X]: String = summon[TC[M[X]]].name
  def viaAlias[X]: String = summon[TC[N[X]]].name
  def viaCase[X]: String = summon[TC[K[X]]].name
  def viaPrefix[X]: String = summon[TC[O.L[X]]].name
  def viaScrutinee[X <: A]: TA[X match { case B => String }] = summon[TA[X match { case B => String }]]
  def viaBareCase[X]: TB[X match { case B => String }] = summon[TB[X match { case B => String }]]
