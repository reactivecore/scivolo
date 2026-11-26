# Tested projects

Open-source Scala 3 projects built with Scivolo's sbt plugin (`sbt-plugin/`), Compile and Test
compiled by Scivolo, their own test suites run on the JVM. Not part of the build or `ci`: tried by
hand in a clone (`just sbt-try DIR clean test`).

| Project | Version | Compile | Test | Last tried |
|---|---|---|---|---|
| [usql](https://github.com/nob13/usql) | 0.6.0 (`v0.6.0`) | yes | 119 of 119 pass (ScalaTest 3.2.20); the PostgreSQL suite needs a server | 2026-11-26 |
