"""The upstream versions of versions.env."""
from pathlib import Path

_LINES = (Path(__file__).resolve().parent.parent / "versions.env").read_text().splitlines()
VERSIONS = dict(l.split("=", 1) for l in _LINES if l and not l.startswith("#"))
SCALA = VERSIONS["UPSTREAM_SCALA"]
NATIVE = VERSIONS["UPSTREAM_SCALA_NATIVE"]
SCALAJS = VERSIONS["UPSTREAM_SCALAJS"]
