object ParentAliasWithoutArgs {
  final abstract class Token[T]
  object Token {
    implicit def default: Token["abc"] = null
  }
  class Good[T](implicit ev: Token[T])
  type Bad[T] = Good[T]
  object A extends Bad
  object B extends Bad()
}
