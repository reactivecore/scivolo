package chess

import chess.format.Fen

def first(fen: Fen.Full): String = fen.value.split(' ').head

@main def exportedopaqueextensions(): Unit = println(first(format.FullFen("a b")))
