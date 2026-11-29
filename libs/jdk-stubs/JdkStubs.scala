// The JDK classes and annotations Scala Native's library sources use and javalib does not define,
// and nativelib's and scala-library's Java classes, for `just lib-compile`: only the members those sources use, Java's static members `@static`.
import scala.annotation.static

package java.lang {
  final class Deprecated extends scala.annotation.StaticAnnotation
  final class FunctionalInterface extends scala.annotation.StaticAnnotation
  final class SuppressWarnings(value: Array[String]) extends scala.annotation.StaticAnnotation
}

package java.lang.annotation {
  trait Annotation { def annotationType(): Class[? <: Annotation] }
}

package java.lang {
  class AssertionError private (message: String, cause: Throwable, unique: Unit) extends Error(message, cause) {
    def this() = this(null, null, ())
    def this(detailMessage: Object) = this(null, null, ())
    def this(detailMessage: scala.Boolean) = this(null, null, ())
    def this(detailMessage: Char) = this(null, null, ())
    def this(detailMessage: Int) = this(null, null, ())
    def this(detailMessage: scala.Long) = this(null, null, ())
    def this(detailMessage: scala.Float) = this(null, null, ())
    def this(detailMessage: scala.Double) = this(null, null, ())
    def this(message: String, cause: Throwable) = this(message, cause, ())
  }

  abstract class ClassValue[T] {
    protected def computeValue(tpe: Class[?]): T
    def get(tpe: Class[?]): T = computeValue(tpe)
    def remove(tpe: Class[?]): Unit = ()
  }
}

package java.lang.invoke {
  final class MethodHandles
  object MethodHandles {
    final class Lookup {
      def lookupClass(): Class[?] = null
      def revealDirect(target: MethodHandle): MethodHandleInfo = null
    }
    @static def constant(tpe: Class[?], value: Object): MethodHandle = null
  }
  abstract class MethodHandle {
    final def asType(newType: MethodType): MethodHandle = this
    def bindTo(x: Object): MethodHandle = this
    def invokeWithArguments(arguments: Object*): Object = null
    def invokeWithArguments(arguments: java.util.List[?]): Object = null
  }
  trait MethodHandleInfo {
    def getName(): String
    def getMethodType(): MethodType
  }
  object MethodHandleInfo {
    @static final val REF_invokeStatic = 6
    @static final val REF_newInvokeSpecial = 8
  }
  final class MethodType {
    def parameterArray(): Array[Class[?]] = null
    def toMethodDescriptorString(): String = null
    def parameterCount(): Int = 0
    def insertParameterTypes(num: Int, ptypesToInsert: Class[?]*): MethodType = this
    def dropParameterTypes(start: Int, end: Int): MethodType = this
    def changeReturnType(nrtype: Class[?]): MethodType = this
  }
  object MethodType {
    @static def fromMethodDescriptorString(descriptor: String, loader: ClassLoader): MethodType = null
  }
  abstract class CallSite { def getTarget(): MethodHandle }
  class ConstantCallSite(target: MethodHandle) extends CallSite { final def getTarget(): MethodHandle = target }
  final class LambdaMetafactory
  object LambdaMetafactory {
    @static final val FLAG_SERIALIZABLE = 1
    @static def altMetafactory(caller: MethodHandles.Lookup, interfaceMethodName: String, factoryType: MethodType,
        args: Object*): CallSite = null
  }
  final class SerializedLambda {
    def getFunctionalInterfaceClass(): String = null
    def getFunctionalInterfaceMethodName(): String = null
    def getFunctionalInterfaceMethodSignature(): String = null
    def getImplClass(): String = null
    def getImplMethodName(): String = null
    def getImplMethodSignature(): String = null
    def getImplMethodKind(): Int = 0
    final def getInstantiatedMethodType(): String = null
    def getCapturedArgCount(): Int = 0
    def getCapturedArg(i: Int): Object = null
  }
  abstract class VarHandle {
    @native def get(args: Object*): Object
    @native def set(args: Object*): Unit
    @native def getVolatile(args: Object*): Object
    @native def setVolatile(args: Object*): Unit
    @native def getAcquire(args: Object*): Object
    @native def setRelease(args: Object*): Unit
    @native def getOpaque(args: Object*): Object
    @native def setOpaque(args: Object*): Unit
    @native def compareAndSet(args: Object*): Boolean
    @native def compareAndExchange(args: Object*): Object
    @native def compareAndExchangeAcquire(args: Object*): Object
    @native def compareAndExchangeRelease(args: Object*): Object
    @native def weakCompareAndSetPlain(args: Object*): Boolean
    @native def weakCompareAndSet(args: Object*): Boolean
    @native def weakCompareAndSetAcquire(args: Object*): Boolean
    @native def weakCompareAndSetRelease(args: Object*): Boolean
    @native def getAndSet(args: Object*): Object
    @native def getAndSetAcquire(args: Object*): Object
    @native def getAndSetRelease(args: Object*): Object
    @native def getAndAdd(args: Object*): Object
    @native def getAndAddAcquire(args: Object*): Object
    @native def getAndAddRelease(args: Object*): Object
    @native def getAndBitwiseOr(args: Object*): Object
    @native def getAndBitwiseOrRelease(args: Object*): Object
    @native def getAndBitwiseOrAcquire(args: Object*): Object
    @native def getAndBitwiseAnd(args: Object*): Object
    @native def getAndBitwiseAndRelease(args: Object*): Object
    @native def getAndBitwiseAndAcquire(args: Object*): Object
    @native def getAndBitwiseXor(args: Object*): Object
    @native def getAndBitwiseXorRelease(args: Object*): Object
    @native def getAndBitwiseXorAcquire(args: Object*): Object
  }
  object VarHandle {
    final class VarHandleDesc
    @static def fullFence(): Unit = ()
    @static def acquireFence(): Unit = ()
    @static def releaseFence(): Unit = ()
    @static def loadLoadFence(): Unit = ()
    @static def storeStoreFence(): Unit = ()
  }
}

package scala.runtime {
  final class MethodHandleConstants
  object MethodHandleConstants {
    @static val LAMBDA_DESERIALIZE_DESERIALIZE_LAMBDA: java.lang.invoke.MethodHandle = null
  }
  final class BoxesRunTime
  object BoxesRunTime {
    @static def boxToBoolean(b: Boolean): java.lang.Boolean = null
    @static def boxToByte(b: Byte): java.lang.Byte = null
    @static def boxToCharacter(c: Char): java.lang.Character = null
    @static def boxToDouble(d: Double): java.lang.Double = null
    @static def boxToFloat(f: Float): java.lang.Float = null
    @static def boxToInteger(i: Int): java.lang.Integer = null
    @static def boxToLong(l: Long): java.lang.Long = null
    @static def boxToShort(s: Short): java.lang.Short = null
  }
}

package scala.collection.concurrent {
  import java.util.concurrent.atomic.{AtomicIntegerFieldUpdater, AtomicReferenceFieldUpdater}

  abstract class BasicNode {
    def string(x$0: Int): String
  }

  private[concurrent] abstract class MainNode[K, V] private[concurrent] () extends BasicNode {
    @volatile var prev: MainNode[K, V] = null
    def cachedSize(x$0: Object): Int
    def knownSize(): Int
    def CAS_PREV(x$0: MainNode[K, V], x$1: MainNode[K, V]): Boolean = false
    def WRITE_PREV(x$0: MainNode[K, V]): Unit = ()
    def READ_PREV(): MainNode[K, V] = prev
  }
  private[concurrent] object MainNode {
    @static final val updater: AtomicReferenceFieldUpdater[MainNode[?, ?], MainNode[?, ?]] = null
  }

  private[concurrent] abstract class CNodeBase[K, V] private[concurrent] () extends MainNode[K, V] {
    @volatile var csize: Int = -1
    def CAS_SIZE(x$0: Int, x$1: Int): Boolean = false
    def WRITE_SIZE(x$0: Int): Unit = ()
    def READ_SIZE(): Int = csize
  }
  private[concurrent] object CNodeBase {
    @static final val updater: AtomicIntegerFieldUpdater[CNodeBase[?, ?]] = null
  }

  private[concurrent] abstract class INodeBase[K, V](x$0: Gen) extends BasicNode {
    @volatile var mainnode: MainNode[K, V] = null
    final val gen: Gen = x$0
    def prev(): BasicNode = null
  }
  private[concurrent] object INodeBase {
    @static final val updater: AtomicReferenceFieldUpdater[INodeBase[?, ?], MainNode[?, ?]] = null
    @static private[concurrent] final val RESTART: Object = null
    @static private[concurrent] final val NO_SUCH_ELEMENT_SENTINEL: Object = null
  }

  private[concurrent] final class Gen private[concurrent] ()
}

package java.lang.reflect {
  trait AnnotatedElement
}

package java.time {
  final class Duration private () {
    def getSeconds(): Long = 0L
    def getNano(): Int = 0
    def toNanos(): Long = 0L
  }

  object Duration {
    @static val ZERO: Duration = new Duration()
    @static def ofDays(days: Long): Duration = ZERO
    @static def ofHours(hours: Long): Duration = ZERO
    @static def ofMinutes(minutes: Long): Duration = ZERO
    @static def ofSeconds(seconds: Long): Duration = ZERO
    @static def ofSeconds(seconds: Long, nanoAdjustment: Long): Duration = ZERO
    @static def ofMillis(millis: Long): Duration = ZERO
    @static def ofNanos(nanos: Long): Duration = ZERO
    @static def of(amount: Long, unit: java.time.temporal.TemporalUnit): Duration = ZERO
  }

  final class Instant private () {
    def getEpochSecond(): Long = 0L
    def getNano(): Int = 0
    def toEpochMilli(): Long = 0L
  }

  object Instant {
    @static val MIN: Instant = new Instant()
    @static val MAX: Instant = new Instant()
    @static def ofEpochMilli(epochMilli: Long): Instant = MIN
    @static def ofEpochSecond(epochSecond: Long): Instant = MIN
    @static def ofEpochSecond(epochSecond: Long, nanoAdjustment: Long): Instant = MIN
  }
}

package java.time.temporal {
  trait TemporalUnit

  enum ChronoUnit extends java.lang.Enum[ChronoUnit] with TemporalUnit {
    case NANOS, MICROS, MILLIS, SECONDS, MINUTES, HOURS, HALF_DAYS, DAYS, WEEKS, MONTHS, YEARS,
      DECADES, CENTURIES, MILLENNIA, ERAS, FOREVER
  }
}

package java.security {
  class SecureRandom extends java.util.Random {
    override def nextBytes(bytes: Array[Byte]): Unit = ()
  }
  trait PrivilegedAction[T] { def run(): T }
  trait PrivilegedExceptionAction[T] { def run(): T }
  class PrivilegedActionException extends Exception { def getException(): Exception = null }
  final class AccessController
  object AccessController {
    @static def doPrivileged[T](action: PrivilegedExceptionAction[T]): T = action.run()
  }
  final class CodeSigner
}

package java.security.cert {
  abstract class Certificate
  abstract class X509Certificate extends Certificate
  class CertificateException extends java.security.GeneralSecurityException
  class CertificateFactory
}

package java.text {
  class DecimalFormatSymbols {
    def getZeroDigit(): Char = '0'
    def getDecimalSeparator(): Char = '.'
    def getGroupingSeparator(): Char = ','
  }

  object DecimalFormatSymbols {
    @static def getInstance(locale: java.util.Locale): DecimalFormatSymbols = new DecimalFormatSymbols()
  }

  abstract class NumberFormat

  class MessageFormat(pattern: String) {
    def parse(source: String): Array[Object] = null
  }

  object NumberFormat {
    @static def getNumberInstance(locale: java.util.Locale): NumberFormat = new DecimalFormat()
  }

  class DecimalFormat extends NumberFormat {
    def getGroupingSize(): Int = 3
  }
}

package javax.security.auth {
  final class Subject {
    def getPrincipals(): java.util.Set[java.security.Principal] = null
  }
}

package javax.security.auth.x500 {
  final class X500Principal
}

package java.io {
  class ObjectInputStream extends InputStream {
    def read(): Int = -1
    def defaultReadObject(): Unit = ()
    final def readObject(): Object = null
    def readBoolean(): Boolean = false
    def readInt(): Int = 0
    def readLong(): Long = 0L
    def readDouble(): Double = 0.0
  }

  object ObjectOutputStream {
    abstract class PutField {
      def put(name: String, value: Boolean): Unit
      def put(name: String, value: Byte): Unit
      def put(name: String, value: Char): Unit
      def put(name: String, value: Short): Unit
      def put(name: String, value: Int): Unit
      def put(name: String, value: Long): Unit
      def put(name: String, value: Float): Unit
      def put(name: String, value: Double): Unit
      def put(name: String, value: Object): Unit
    }
  }

  class ObjectOutputStream extends OutputStream {
    def write(b: Int): Unit = ()
    def defaultWriteObject(): Unit = ()
    def putFields(): ObjectOutputStream.PutField = null
    def writeFields(): Unit = ()
    final def writeObject(obj: Object): Unit = ()
    def writeBoolean(v: Boolean): Unit = ()
    def writeInt(v: Int): Unit = ()
    def writeLong(v: Long): Unit = ()
    def writeDouble(v: Double): Unit = ()
  }
}

package java.nio.channels {
  trait AsynchronousChannel extends Channel
  abstract class AsynchronousFileChannel extends AsynchronousChannel
  abstract class DatagramChannel
}

package java.nio.file {
  abstract class FileStore
}

package java.util {
  final class Locale(language: String) {
    def getLanguage(): String = language
  }

  object Locale {
    @static val ROOT: Locale = new Locale("")
  }
}

package scala.scalanative.runtime {
  abstract class UnsupportedFeature

  object UnsupportedFeature {
    @static def threads(): Unit = ()
    @static def virtualThreads(): Unit = ()
    @static def continuations(): Unit = ()
  }
}
