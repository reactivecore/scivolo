trait Base { type H[+A, -B, C] }

object Test {
  type Contra = { type G[-X] >: Any => Nothing <: X => Any }
  type Mixed = { type G[+X, -Y, Z] <: (Y => X) | Array[Z] }
  type Lower = { type G[+X] >: List[X] }
  type Inner = { type G[+X <: String] <: Seq[X]; type I[-Y] = G[String] => Y => Unit }
  type Refining = Base { type H[+A, -B, C] = B => A }

  def up[T <: { type G[+X] <: Seq[X] }](t: T): Unit = ()

  def covariant: { type G[+X] <: Seq[X] } = new { type G[+X] = List[X] }
  def contra: { type G[-X] <: X => Any } = new { type G[-X] = X => Any }
  def mixed: { type G[+X, -Y, Z] <: Y => X } = new { type G[+X, -Y, Z] = Y => X }
  def invariant: { type G[X] <: Array[X] } = new { type G[X] = Array[X] }

  def main(args: Array[String]): Unit = {
    up(covariant)
    println(covariant != null && contra != null && mixed != null && invariant != null)
  }
}
