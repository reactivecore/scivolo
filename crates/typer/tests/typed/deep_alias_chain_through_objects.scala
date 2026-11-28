// Aliases through objects 20 deep: their members are found and the chain is no cycle.
object O0 { type T = O1.T }
object O1 { type T = O2.T }
object O2 { type T = O3.T }
object O3 { type T = O4.T }
object O4 { type T = O5.T }
object O5 { type T = O6.T }
object O6 { type T = O7.T }
object O7 { type T = O8.T }
object O8 { type T = O9.T }
object O9 { type T = O10.T }
object O10 { type T = O11.T }
object O11 { type T = O12.T }
object O12 { type T = O13.T }
object O13 { type T = O14.T }
object O14 { type T = O15.T }
object O15 { type T = O16.T }
object O16 { type T = O17.T }
object O17 { type T = O18.T }
object O18 { type T = O19.T }
object O19 { type T = O20.T }
object O20 { type T = Int }
object Test { val x: O0.T = 1; val y = x + 1 }
