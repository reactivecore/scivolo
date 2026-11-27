object ClosureWildcardCaptureAvoided:
  case class FieldResult[F](value: F)
  case class Description[F](value: F)
  def ofList[T](xs: List[Option[T]]): List[T] = xs.flatten
  def convert[F](field: FieldResult[F]): Option[Description[F]] = Some(Description(field.value))
  def described(fields: List[FieldResult[?]]): List[Description[?]] = ofList(fields.map(convert(_)))
