import java.io.StringReader
import javax.xml.parsers.DocumentBuilderFactory
import jdk.jfr.Name
import org.w3c.dom.Document
import org.xml.sax.InputSource

@main def jdkroots =
  val source = new InputSource(new StringReader("<a><b/></a>"))
  val document: Document = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(source)
  println(document.getDocumentElement.getNodeName)
  println(document.getElementsByTagName("b").getLength)
  println(classOf[Name].getName)
