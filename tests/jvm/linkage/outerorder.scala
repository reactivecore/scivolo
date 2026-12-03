package outerorder

class Box(val label: String):
  trait Shown:
    def show = s"$label: $name"
    def name: String
  private trait Loud extends Shown:
    def name = "loud"
  private class LoudImpl extends Loud
  def loud = new LoudImpl().show
