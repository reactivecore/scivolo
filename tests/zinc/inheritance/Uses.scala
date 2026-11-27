package inh

class Box:
  def local(): Shape =
    class Circle(r: Double) extends Shape:
      def name = "circle"
      def area = r * r * 3.0
    Circle(2.0)

  def anonymous: Named = new Named:
    def name = "anon"

  val sam: Runnable = () => println(Unit.area)

trait Mixed extends Square with Named
