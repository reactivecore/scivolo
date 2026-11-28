package legacy

object Stubbing:
  def unreached: Int = Probe.probe
  def plain: Int = 2
