import java.security.{NoSuchAlgorithmException, SecureRandom}
import java.util.UUID

object securerandom {
  def main(args: Array[String]): Unit = {
    val uuid = UUID.randomUUID()
    println(s"${uuid.toString.length} ${uuid.version} ${uuid != UUID.randomUUID()}")

    val random = new SecureRandom()
    println(s"${random.getAlgorithm} ${random.nextLong() != random.nextLong()}")
    val (a, b) = (new Array[Byte](32), new Array[Byte](32))
    random.nextBytes(a)
    new SecureRandom(Array[Byte](1, 2)).nextBytes(b)
    println(!java.util.Arrays.equals(a, b))
    println(s"${random.generateSeed(5).length} ${SecureRandom.getSeed(0).length} ${random.nextInt(10) < 10}")

    println(SecureRandom.getInstanceStrong().getAlgorithm)
    println(SecureRandom.getInstance("sha1prng").getAlgorithm)
    try SecureRandom.getInstance("NoSuch")
    catch { case e: NoSuchAlgorithmException => println(e.getMessage) }

    val names = List("NativePRNG", "NativePRNGBlocking", "NativePRNGNonBlocking", "SHA1PRNG", "DRBG")
    println(names.map(SecureRandom.getInstance(_).toString).mkString(" | "))
    val sha1 = SecureRandom.getInstance("SHA1PRNG")
    sha1.setSeed(0L)
    try sha1.setSeed(42L)
    catch { case e: UnsupportedOperationException => println(e.getMessage) }
    sha1.nextInt()
    sha1.setSeed(42L)
    println(sha1.nextInt(10) < 10)
  }
}
