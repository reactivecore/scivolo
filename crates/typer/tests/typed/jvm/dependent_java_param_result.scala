import java.util.ArrayList

object DependentJavaParamResult {
  def u(x: ArrayList[?] | ArrayList[String]) = x.get(0)
  val r = u(new ArrayList[String]())
}
