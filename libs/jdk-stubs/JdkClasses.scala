// JDK classes javalib does not define that library sources import. Every frontend's library has
// their TASTy without NIR (ADR 0072), so a use of one fails to link, as in Scala Native, but for
// those the overlay defines (`Field`, `Method`, `SecureRandom`, ADR 0008).
import scala.annotation.static

package java.io {
  class Console extends Flushable {
    def writer(): PrintWriter = null
    def reader(): Reader = null
    def readLine(): String = null
    def flush(): Unit = ()
  }

  class SequenceInputStream(s1: InputStream, s2: InputStream) extends InputStream {
    def this(e: java.util.Enumeration[? <: InputStream]) = this(null, null)
    override def available(): Int = 0
    def read(): Int = 0
    override def read(b: Array[Byte], off: Int, len: Int): Int = 0
    override def close(): Unit = ()
    override def transferTo(out: OutputStream): Long = 0L
  }
}

package java.lang.reflect {
  final class Field extends AccessibleObject {
    def get(obj: Object): Object = null
    override def setAccessible(flag: scala.Boolean): Unit = ()
    def getName(): String = null
    def getType(): Class[?] = null
    def getDeclaringClass(): Class[?] = null
    def getModifiers(): Int = 0
    def isSynthetic(): scala.Boolean = false
    def isEnumConstant(): scala.Boolean = false
    def set(obj: Object, value: Object): Unit = ()
    def toGenericString(): String = null
  }
  final class Method extends Executable {
    override def setAccessible(flag: scala.Boolean): Unit = ()
    def getName(): String = null
    def getParameterTypes(): scala.Array[Class[?]] = null
    def invoke(obj: Object, args: scala.Array[Object] @scala.annotation.internal.Repeated): Object = null
  }
}

package java.net {
  final class URL(spec: String) {
    final def openStream(): java.io.InputStream = null
    override def toString(): String = null
  }
}

package java.security {
  class SecureRandom extends java.util.Random {
    def this(seed: Array[Byte]) = this()
    def getAlgorithm(): String = null
    def setSeed(seed: Array[Byte]): Unit = ()
    def generateSeed(numBytes: Int): Array[Byte] = null
    override def nextBytes(bytes: Array[Byte]): Unit = ()
  }
  object SecureRandom {
    @static def getInstance(algorithm: String): SecureRandom = null
    @static def getInstanceStrong(): SecureRandom = null
    @static def getSeed(numBytes: Int): Array[Byte] = null
  }
}

package sun.nio.cs {
  final class StreamEncoder private () extends java.io.Writer {
    def write(cbuf: Array[Char], off: Int, len: Int): Unit = ()
    def flush(): Unit = ()
    def close(): Unit = ()
  }
}
