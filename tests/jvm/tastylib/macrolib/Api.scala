package th
object Api:
  transparent inline def len(inline s: String): Any = ${ Impl.lenImpl('s) }
