package inl
@annotation.implicitNotFound("no A ${T}")
trait Ta[T]
object Ta:
  inline def d[T]: Ta[T] =     compiletime.summonInline[Ta[T]]
