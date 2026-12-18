package core

import scala.scalanative.libc.string.strlen
import scala.scalanative.unsafe.*

object CLength:
  def of(s: String): Int =
    Zone:
      strlen(toCString(s)).toInt
