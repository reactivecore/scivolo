import scala.quoted.*
object KindSummon { def summoned(using Quotes): Any = summon[Type[Tuple.Concat]] }
