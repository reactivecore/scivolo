object javainterfaceparents {
  def main(args: Array[String]): Unit = {
    val marker = new java.util.EventListener() {}
    println(marker.isInstanceOf[java.util.EventListener])
    val listener = new java.awt.event.ActionListener() {
      def actionPerformed(e: java.awt.event.ActionEvent): Unit = println("acted")
    }
    listener.actionPerformed(null)
  }
}
