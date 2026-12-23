package java.security

import java.io.{FileInputStream, IOException}

/** A random number generator whose bytes come from `/dev/urandom`, as the JDK's `NativePRNG`.
 *  A seed adds nothing to them; seeding a `SHA1PRNG` before its first use, which makes the
 *  JDK's output repeat the seed's, throws `UnsupportedOperationException`. `toString` gives
 *  the JDK's for the algorithm.
 */
class SecureRandom private (algorithm: String, description: String) extends java.util.Random(0L) {
  private var used = false

  def this() = this(SecureRandom.Default, SecureRandom.Default)

  def this(seed: Array[Byte]) = this()

  def getAlgorithm(): String = algorithm

  override def toString(): String = description

  override def setSeed(seed: Long): Unit = if (seed != 0L) refuseRepeatable()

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
      throw new UnsupportedOperationException(s"$algorithm seeded before its first use (repeatable output)")
}

object SecureRandom {
  private final val Default = "NativePRNG"
  private final val Sha1 = "SHA1PRNG"
  private final val Strong = "NativePRNGBlocking"
  private final val Source = "/dev/urandom"

  private val Algorithms = Array(Default, Strong, "NativePRNGNonBlocking", Sha1, "DRBG")
  private val Descriptions =
    Array(Default, "Blocking", "NonBlocking", "SecureRandom", "Hash_DRBG,SHA-256,128,reseed_only")

  def getInstance(algorithm: String): SecureRandom = {
    java.util.Objects.requireNonNull(algorithm, "null algorithm name")
    var i = 0
    while (i < Algorithms.length && !Algorithms(i).equalsIgnoreCase(algorithm)) i += 1
    if (i < Algorithms.length) new SecureRandom(algorithm, Descriptions(i))
    else throw new NoSuchAlgorithmException(s"$algorithm SecureRandom not available")
  }

  def getInstanceStrong(): SecureRandom = getInstance(Strong)

  def getSeed(numBytes: Int): Array[Byte] = {
    if (numBytes < 0) throw new IllegalArgumentException("numBytes cannot be negative")
    val bytes = new Array[Byte](numBytes)
    read(bytes)
    bytes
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
