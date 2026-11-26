import java.util.{HashMap, Map}

def overriding[K, V](h: HashMap[K, V] & Map[? <: String, ?]) = h.keySet()
def same[K, V](h: Map[K, V] & Map[? <: String, ?]) = h.keySet()
def apart[K, V](h: HashMap[K, V] & Map[String, ?]) = h.keySet()
