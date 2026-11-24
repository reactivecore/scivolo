class P:
  def start(): Boolean = true
  inline transparent def maybeStart(inline isNew: Boolean = false) =
    inline if isNew then start() else (start(): Unit)
  def inside(): Boolean =
    maybeStart()
    val colonized = maybeStart(isNew = true)
    colonized

object Q:
  val p = P()
  val a: Unit = p.maybeStart()
  val b: Boolean = p.maybeStart(isNew = true)
