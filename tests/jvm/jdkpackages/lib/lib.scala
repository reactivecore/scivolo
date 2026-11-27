package lib

import java.time.Instant

object Times {
  def seen: Option[Instant] = None

  def make(hour: Int): Instant = Instant.EPOCH.plusSeconds(hour * 3600L)
}
