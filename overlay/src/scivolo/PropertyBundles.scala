package scivolo

import java.io.InputStreamReader
import java.nio.charset.StandardCharsets
import java.util.{Collections, Enumeration, MissingResourceException, Properties, ResourceBundle}

/**
 * `ResourceBundle.getBundle(baseName)` over the property files of the class path, as the JDK's
 * default control finds them for the default locale of the properties `user.language`,
 * `user.country` and `user.variant`: the file of the most specific candidate name,
 * `baseName_language_COUNTRY_variant` down to `baseName`, its parents the files of the less
 * specific ones; `MissingResourceException` without any.
 */
object PropertyBundles {
  def bundle(baseName: String): ResourceBundle = {
    val parts = List("user.language", "user.country", "user.variant").map(System.getProperty(_, ""))
    val locale = parts.takeWhile(_.nonEmpty).mkString("_")
    var found: ResourceBundle = null
    for (name <- candidates(baseName, parts).reverse) {
      val loaded = load(name)
      if (loaded != null) {
        if (found != null) loaded.setParent(found)
        found = loaded
      }
    }
    if (found == null)
      throw new MissingResourceException(
        s"Can't find bundle for base name $baseName, locale $locale",
        s"${baseName}_$locale",
        ""
      )
    found
  }

  /** The candidate bundle names of `baseName` for the locale of `parts` (language, country,
   * variant), the most specific first. */
  private def candidates(baseName: String, parts: List[String]): List[String] = {
    val named = (1 to parts.length).reverse.toList.flatMap { n =>
      val used = parts.take(n)
      if (used.last.isEmpty) None else Some(baseName + used.mkString("_", "_", ""))
    }
    named :+ baseName
  }

  /** The bundle of the property file of bundle name `name`, null without one. */
  private def load(name: String): ResourceBundle = {
    val in = classOf[PropertiesBundle].getResourceAsStream("/" + name.replace('.', '/') + ".properties")
    if (in == null) null
    else
      try {
        val props = new Properties()
        props.load(new InputStreamReader(in, StandardCharsets.UTF_8))
        new PropertiesBundle(props)
      } finally in.close()
  }
}

/** A bundle of the properties of a property file. */
final class PropertiesBundle(props: Properties) extends ResourceBundle {
  protected def handleGetObject(key: String): Object = props.getProperty(key)
  def getKeys(): Enumeration[String] = Collections.enumeration(props.stringPropertyNames())
}
