package opaquetuples

object Flags:
  object opaques:
    opaque type FlagSet = Long
    def flag(i: Int): FlagSet = 1L << i
  import opaques.*
  private def three(i: Int): (FlagSet, FlagSet, FlagSet) = (flag(i), flag(i + 1), flag(i + 2))
  val (first @ _, second @ _, _) = three(3)
