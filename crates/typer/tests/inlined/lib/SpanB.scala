package inl
@annotation.implicitNotFound("no B ${T}")
trait Tb[T]
object Tb:
  inline def d[T]: Tb[T] =
    compiletime.summonInline[Tb[T]]
