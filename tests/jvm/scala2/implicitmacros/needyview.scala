import implicitmacros.*

object NeedyView {
  def main(args: Array[String]): Unit = {
    import implicitmacros.LowViews.plainTarget
    locally {
      import implicitmacros.NeedyViews.toTarget
      val t: Target = new Source
      println(t.text)
    }
  }
}
