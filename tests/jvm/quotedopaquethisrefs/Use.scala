opaque type Top = Int

object Ids:
  opaque type Id = Int
  val inside = List(T.ref[Id], T.ref[Ids.Id], T.transparentRef[Ids.Id], T.summon[Ids.Id])
  object Nested:
    opaque type Text = String
    val inside = List(T.ref[Text], T.ref[Ids.Nested.Text], T.ref[Ids.Id])

object Use:
  def main(args: Array[String]): Unit =
    println(T.ref[Ids.Id])
    println(T.transparentRef[Ids.Id])
    println(T.ref[Ids.Nested.Text])
    println(T.ref[Top])
    println(T.summon[Ids.Id])
    println(T.transparentSummon[Ids.Id])
    println(Ids.inside)
    println(Ids.Nested.inside)
