object OtherFile {
  def own: Int @ann(9) = 2
  def box = Parts.box
  def getter(g: Getters) = g.f
  def end(e: Ends) = List(e.x, e.y)
}
