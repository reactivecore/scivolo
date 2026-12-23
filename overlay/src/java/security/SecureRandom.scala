package java.security

import java.io.{FileInputStream, IOException}

/** A random number generator whose bytes come from `/dev/urandom`, as the JDK's `NativePRNG`.
 *  A seed adds nothing to them; seeding a `SHA1PRNG` before its first use, which makes the
 *  JDK's output repeat the seed's, throws `UnsupportedOperationException`.
 */
class SecureRandom private (algorithm: String) extends java.util.Random(0L) {
  private var used = false

  def this() = this(SecureRandom.Default)

  def this(seed: Array[Byte]) = this(SecureRandom.Default)

  def getAlgorithm(): String = algorithm

  override def toString(): String = algorithm

  override def setSeed(seed: Long): Unit = refuseRepeatable()

  def setSeed(seed: Array[Byte]): Unit = refuseRepeatable()

  override def nextBytes(bytes: Array[Byte]): Unit = {
    used = true
    SecureRandom.read(bytes)
  }

  def generateSeed(numBytes: Int): Array[Byte] = SecureRandom.getSeed(numBytes)

  final override protected def next(bits: Int): Int = {
    val bytes = new Array[Byte](4)
    nextBytes(bytes)
    val all = (bytes(0) & 0xff) << 24 | (bytes(1) & 0xff) << 16 | (bytes(2) & 0xff) << 8 | bytes(3) & 0xff
    all >>> (32 - bits)
  }

  private def refuseRepeatable(): Unit =
    if (!used && algorithm.equalsIgnoreCase(SecureRandom.Sha1))
      throw new UnsupportedOperationException(s"$algorithm with a seed of its own (repeatable output)")
}

object SecureRandom {
  private final val Default = "NativePRNG"
  private final val Sha1 = "SHA1PRNG"
  private final val Strong = "NativePRNGBlocking"
  private final val Source = "/dev/urandom"

  def getInstance(algorithm: String): SecureRandom = {
    java.util.Objects.requireNonNull(algorithm, "null algorithm name")
    if (known(algorithm)) new SecureRandom(algorithm)
    else throw new NoSuchAlgorithmException(s"$algorithm SecureRandom not available")
  }

  def getInstanceStrong(): SecureRandom = new SecureRandom(Strong)

  def getSeed(numBytes: Int): Array[Byte] = {
    if (numBytes < 0) throw new IllegalArgumentException("numBytes cannot be negative")
    val bytes = new Array[Byte](numBytes)
    read(bytes)
    bytes
  }

  private def known(algorithm: String): Boolean = {
    val names = Array(Default, Strong, "NativePRNGNonBlocking", Sha1, "DRBG")
    var i = 0
    while (i < names.length && !names(i).equalsIgnoreCase(algorithm)) i += 1
    i < names.length
  }

  private def read(bytes: Array[Byte]): Unit = {
    val in = new FileInputStream(Source)
    try {
      var done = 0
      while (done < bytes.length) {
        val n = in.read(bytes, done, bytes.length - done)
        if (n < 0) throw new IOException(s"$Source ended")
        done += n
      }
    } finally in.close()
  }
}
