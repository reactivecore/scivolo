package java.util

abstract class ResourceBundle {
  protected def handleGetObject(key: String): Object
  def getKeys(): Enumeration[String]
  def setParent(parent: ResourceBundle): Unit = ???
}

/** `getBundle` for bundles of property files on the class path. */
object ResourceBundle {
  def getBundle(baseName: String): ResourceBundle = scivolo.PropertyBundles.bundle(baseName)
}
