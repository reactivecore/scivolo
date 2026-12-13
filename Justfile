# Build, lint and test commands. `just --list` shows everything.

set dotenv-load
set dotenv-filename := "versions.env"

# The Scala version of dotty, the libraries and the oracles (versions.env).
SCALA := env("UPSTREAM_SCALA")

# CI must not update the lockfile; a developer shell may.
locked := if env_var_or_default("CI", "") == "" { "" } else { "--locked" }

# Scala Native's library jars, copied into the repo by `just libs`.
export SCIVOLO_LIBS := justfile_directory() + "/ref/libs"

# The library image of development runs.
export SCIVOLO_CACHE := justfile_directory() + "/tmp/cache"

# The modules of Scala Native's library with a jar of their own, windowslib left out.
NATIVE_JARS := "nativelib clib posixlib javalib auxlib scalalib test-interface-sbt-defs test-interface junit-runtime"

# The modules of `lib-compile all`.
LIB_MODULES := "nativelib clib posixlib windowslib javalib auxlib scalalib test-interface-sbt-defs test-interface-common test-interface junit-runtime"

# The Scala Native version whose library, plugin and toolchain the recipes use (versions.env).
NATIVE := env("UPSTREAM_SCALA_NATIVE")

default: gates

# Compile Scala Native's shared unit tests (default: the language tests in `scala`) and run
# them in the VM. Needs `ref/scala-native` (`just fetch-scala-native`) and scala-cli.
sn-tests *dirs:
    scripts/sn-tests.sh {{ dirs }}
    cargo build -q --release -p scivolo -p scivolo-fetch
    scripts/sn-run.sh

# Run test program `name` from tests/programs in the release VM, stopped after `SCIVOLO_TIMEOUT`
# seconds (default 60).
run name *args: release
    SCIVOLO_TIMEOUT=${SCIVOLO_TIMEOUT:-60} target/release/scivolo --cp tests/programs/{{ name }} {{ name }} {{ args }}

# Run a `.scala` or `.sc` file (relative to the current directory), compiled unless cached.
[no-cd]
script file *args: release
    {{ justfile_directory() }}/target/release/scivolo {{ file }} {{ args }}

# Build method `entry` (an `(Int) => Int`) of test program `name` as the native executable
# tmp/aot/<name>, which prints the method's result for its first argument.
aot-build name entry:
    cargo build -q --release -p scivolo-aot -p scivolo-fetch
    perl -e 'alarm 20; exec @ARGV' target/release/scivolo-aot --cp tests/programs/{{ name }} --entry {{ entry }} -o tmp/aot/{{ name }}

# Build test program `name` (main class `name`) as the native executable tmp/aot/<name> and
# compare its output with its `.check` file; compile and run stop after 20 s each.
aot-check name:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -q --release -p scivolo-aot -p scivolo-fetch
    perl -e 'alarm 20; exec @ARGV' target/release/scivolo-aot --cp tests/programs/{{ name }} -o tmp/aot/{{ name }} {{ name }}
    perl -e 'alarm 20; exec @ARGV' tmp/aot/{{ name }} > tmp/aot/{{ name }}.out
    diff tmp/aot/{{ name }}.out tests/programs/{{ name }}/{{ name }}.check
    echo "{{ name }}: ok"

# Build every test program as a native executable and compare each output with its `.check`
# file, compile and run stopped after 20 s each; failures with the first line of their error, or
# `timeout (compile)` / `timeout (run)`, go to tmp/aot/failures.txt.
aot-check-all:
    #!/usr/bin/env bash
    cargo build -q --release -p scivolo-aot -p scivolo-fetch
    mkdir -p tmp/aot
    : > tmp/aot/failures.txt
    pass=0; fail=0
    failed() { fail=$((fail + 1)); echo "$1: $2" >> tmp/aot/failures.txt; }
    for dir in tests/programs/*/; do
      name=$(basename "$dir")
      [ -f "$dir$name.check" ] || continue
      perl -e 'alarm 20; exec @ARGV' target/release/scivolo-aot --cp "$dir" -o "tmp/aot/$name" "$name" 2> "tmp/aot/$name.err"
      status=$?
      if [ $status -eq 142 ]; then failed "$name" "timeout (compile)"; continue; fi
      if [ $status -ne 0 ]; then failed "$name" "$(head -c 300 "tmp/aot/$name.err" | head -n 1)"; continue; fi
      perl -e 'alarm 20; exec @ARGV' "tmp/aot/$name" > "tmp/aot/$name.out" 2>> "tmp/aot/$name.err"
      status=$?
      if [ $status -eq 142 ]; then failed "$name" "timeout (run)"; continue; fi
      if [ $status -ne 0 ] || ! diff -q "tmp/aot/$name.out" "$dir$name.check" > /dev/null; then
        failed "$name" "exit $status: $(head -c 300 "tmp/aot/$name.err" | head -n 1)"
        continue
      fi
      pass=$((pass + 1))
    done
    echo "aot: $pass passed, $fail failed (tmp/aot/failures.txt)"

# Build the `.scala` files of directory `dir` (main class `main`) from source as the native
# executable tmp/aot/src/<main> through the own frontend, and run it with `args`; compile and run
# stop after 20 s each.
aot-src dir main *args:
    cargo build -q --release -p scivolo-aot -p scivolo-fetch
    mkdir -p tmp/aot/src
    perl -e 'alarm 20; exec @ARGV' target/release/scivolo-aot -o tmp/aot/src/{{ main }} --main {{ main }} {{ dir }}
    perl -e 'alarm 20; exec @ARGV' tmp/aot/src/{{ main }} {{ args }}

# Build every test program from its `.scala` sources as a native executable and compare each
# output with its `.check` file, compile and run stopped after 20 s each; rows go to
# tmp/aot/src/results.tsv, the failures grouped by reason to tmp/aot/src/refusals.txt.
aot-src-all: fetch-libs
    cargo build -q --release -p scivolo-aot -p scivolo-fetch
    python3 scripts/aot_src.py

# Build the dotty tests the VM passes (default: all; a number `n`: an evenly spaced sample of
# `n`; else the comma-separated names `n`) as native executables and compare them with their
# `.check`, 20 s per compile and run; results in tmp/aot/dotty/results.tsv.
aot-dotty n="0":
    cargo build -q --release -p scivolo-aot -p scivolo-fetch
    python3 scripts/aot-dotty.py '{{ n }}'

# Build as aot-build does and run the executable with `args`, stopped after 20 s.
aot-run name entry *args: (aot-build name entry)
    perl -e 'alarm 20; exec @ARGV' tmp/aot/{{ name }} {{ args }}

# Start the REPL in the release build; `--dep COORDINATE` adds a library fetched by scivolo-fetch.
[no-cd]
repl *args: release
    {{ justfile_directory() }}/target/release/scivolo {{ args }}

# Compare test programs (default: all) with their `.check` files, with wall time.
check *names: release
    python3 scripts/program_runs.py check {{ names }}

# Compile test program `name` with Scala Native into its committed NIR and `.check`.
program-update name:
    python3 scripts/programs.py update {{ name }}

# List test programs (default: all) whose committed NIR or `.check` differs from a rebuild.
programs-stale *names:
    cargo build -q --release -p scivolo-nir-dump
    python3 scripts/programs.py stale {{ names }}

# The same for the test programs changed since commit `ref` (all if their build changed).
programs-stale-since ref:
    cargo build -q --release -p scivolo-nir-dump
    python3 scripts/programs.py stale-since '{{ ref }}'

# Print NIR file, directory or jar `path` as text; `?` may stand for `$` (a glob).
nir-dump path *args:
    cargo build -q --release -p scivolo-nir-dump
    target/release/scivolo-nir-dump {{ args }} {{ path }}

# Diff the NIR of class `class` (`?` standing for `$`) of Scala file `file` as Scala Native and
# the lowering compile it, definitions sorted, with positions; Scala Native's from the test
# program of that name, else compiled with Scala 3.9.0 into tmp/sn/3.9.0/ when older than `file`.
# The var slots of methods with more than four are matched by name (`var-order`, nir_compare.py).
nir-cmp file class:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -q --release -p scivolo-nir-dump -p scivolo-lower
    base=$(basename '{{ file }}' .scala)
    sn="tests/programs/$base"
    if [ ! -d "$sn" ]; then
        sn="tmp/sn/{{ SCALA }}/$base"
        if [ ! -d "$sn" ] || [ '{{ file }}' -nt "$sn" ]; then
            rm -rf "$sn"
            scala-cli --power compile --native --native-version {{ NATIVE }} -S {{ SCALA }} --server=false -d "$sn" '{{ file }}' > /dev/null
        fi
    fi
    target/release/scivolo-lower '{{ file }}' "tmp/lowered/$base" > /dev/null
    dump() { target/release/scivolo-nir-dump --debug --sorted "$1" | grep -v '^// \|^# '; }
    theirs=$(dump $sn/{{ class }}.nir)
    ours=$(dump tmp/lowered/$base/{{ class }}.nir)
    aligned=$(python3 scripts/nir_compare.py <(echo "$theirs") <(echo "$ours"))
    if diff <(echo "$aligned") <(echo "$ours"); then
        [ "$aligned" = "$theirs" ] && echo "same: {{ class }}" || echo "var-order: {{ class }}"
    elif [ "$aligned" != "$theirs" ]; then
        echo "differ: {{ class }} (also var-order)"
    fi

# Search the files under `paths` (default: the repository but target/ and .git/) for extended
# regular expression `pattern`, with line numbers; `.` may stand for `$`.
[positional-arguments]
grep pattern *paths='.':
    @grep -rnE --exclude-dir=target --exclude-dir=.git -e "$@"

# List the files under `dir` (default: the repository but target/ and .git/) whose name matches
# glob `name`; `?` may stand for `$`.
files name dir='.':
    find {{ quote(dir) }} \( -name target -o -name .git \) -prune -o -name {{ quote(name) }} -print

# Copy the sources of crate `name_version` (e.g. ureq-3.5.2) from Cargo's registry to tmp/crates/.
crate-src name:
    mkdir -p tmp/crates && cp -R ~/.cargo/registry/src/*/{{ name }} tmp/crates/

# Compare the files `scivolo-fetch ARGS` lists with those of `coursier fetch ARGS`, by their path
# in the repository; `file://.` in ARGS stands for crates/fetch/tests/repo.
fetch-cmp *args:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -q -p scivolo-fetch
    mkdir -p tmp/fetch-cmp
    args='{{ args }}'
    args=${args//file:\/\/./file://{{ justfile_directory() }}/crates/fetch/tests/repo}
    norm() { sed -E 's#^.*/tests/repo/##; s#^.*/maven2/##'; }
    coursier fetch $args | norm > tmp/fetch-cmp/coursier.txt
    target/debug/scivolo-fetch $args | norm > tmp/fetch-cmp/scivolo.txt
    diff tmp/fetch-cmp/coursier.txt tmp/fetch-cmp/scivolo.txt && echo "same: $(wc -l < tmp/fetch-cmp/coursier.txt) files"

# Compile the library overlay (overlay/src) with Scala Native into its committed NIR (overlay/nir).
overlay:
    cargo build -q --release -p scivolo-nir-dump
    python3 scripts/overlay.py build

# Whether the committed overlay NIR differs from a rebuild.
overlay-stale:
    cargo build -q --release -p scivolo-nir-dump
    python3 scripts/overlay.py stale

# Compile Scala Native's unit tests (`all`, or directories) and tests/junit into NIR.
sn-build *dirs:
    scripts/sn-tests.sh {{ dirs }}

# Wall time of test program `name` over `runs` runs, after one warm-up run.
bench name runs="10" *args: release
    python3 scripts/bench.py {{ name }} {{ runs }} {{ args }}

# Like bench, alternating runs between the scivolo binary `base` and the release VM.
bench-base base name runs="10" *args: release
    python3 scripts/bench.py --base {{ base }} {{ name }} {{ runs }} {{ args }}

# Like bench, alternating cold runs and runs from a fresh heap snapshot (tmp/bench-snapshot.bin).
bench-snapshot name runs="10" *args: release
    rm -f tmp/bench-snapshot.bin
    python3 scripts/bench.py --snapshot tmp/bench-snapshot.bin {{ name }} {{ runs }} {{ args }}

# The test programs started from a heap snapshot; `snapshot-diff programs` with it compares them
# with a cold baseline.
check-snapshot *names: release
    rm -f tmp/check-snapshot.bin
    SCIVOLO_SNAPSHOT=tmp/check-snapshot.bin target/release/scivolo --cp tests/programs/hello hello > /dev/null
    SCIVOLO_SNAPSHOT=$(pwd)/tmp/check-snapshot.bin python3 scripts/program_runs.py check {{ names }}

# Edit-then-run time of Scala script `file`, cache miss and hit.
bench-edit file runs="10": release
    python3 scripts/bench_edit.py {{ file }} {{ runs }}

# Like bench-edit, alternating runs between the scivolo binary `base` and the release one.
bench-edit-base base file runs="10": release
    python3 scripts/bench_edit.py --base {{ base }} {{ file }} {{ runs }}

# Time scivolo-jvm, scivolo-lower and scalac 3.9.0 (cold, and warm in one JVM) compiling all files
# of `codebase` (tasty-core, upickle-core, scalalib, javalib, compiler, compiler-accepted,
# compiler-half or all) as one unit, `runs` times each; tables under tmp/bench-compile. javalib needs
# `just lib-oracle`; compiler-accepted and compiler-half a compiler run first.
bench-compile codebase="all" runs="3": fetch-libs fetch-scala-native
    cargo build -q --release -p scivolo-jvm -p scivolo-lower
    python3 scripts/bench_compile.py '{{ codebase }}' '{{ runs }}'

# Compile each program of tests/jvm with scivolo-jvm and of tests/js with scivolo-js on 1, 2 and 8
# threads and require the same exit status, stderr and output bytes (ADR 0147); a program of several
# Scala files also with `--processes` 2 and one per file, but for what depends on the partition (ADR
# 0158, scripts/par_check.py); `compiler` also Scala 3's compiler as bench-compile compiles it. Work
# files under tmp/par-check.
par-check *args: fetch-libs
    cargo build -q --release -p scivolo-jvm -p scivolo-js
    python3 scripts/par_check.py {{ args }}

# Run test program `name` with call and instruction counts on stderr (`SCIVOLO_PROFILE`).
vm-profile name *args: release
    SCIVOLO_PROFILE=1 target/release/scivolo --cp tests/programs/{{ name }} {{ name }} {{ args }}

# Lower each Scala file of Scala Native library `module` (nativelib, clib, posixlib, windowslib,
# javalib, auxlib, scalalib, test-interface-sbt-defs, test-interface-common, test-interface,
# junit-runtime or all; files whose paths contain `filter`) through the own frontend and compare
# its NIR with lib-oracle's, else the published jar's; results under tmp/lib/<module>.
lib-compile module filter="": fetch-libs fetch-scala-native
    cargo build -q --release -p scivolo-lower -p scivolo-nir-dump
    python3 scripts/lib-compile.py '{{ module }}' '{{ filter }}'

# Lower `module` in one unit, as Scala Native's build compiles it (lib-compile's units with a
# `filter`), with TASTy, and compare its TASTy with lib-oracle's; results under tmp/lib/<module>
# (tasty.tsv, tasty-groups.txt, tasty-diffs/).
lib-tasty module filter="": fetch-libs fetch-scala-native
    cargo build -q --release -p scivolo-lower
    python3 scripts/lib-tasty.py '{{ module }}' '{{ filter }}'

# Build Scala Native library `module` as its published jar: our NIR, its C resources, our TASTy
# if the published jar has TASTy (javalib's into its own jar) and a manifest, in
# tmp/lib/<module>/; compare it with lib-compile's oracle and the published jar.
lib-jar module: fetch-libs fetch-scala-native
    cargo build -q --release -p scivolo-lower -p scivolo-nir-dump
    python3 scripts/lib-jar.py '{{ module }}'

# `sn-report 1800` with lib-jar's jars of `modules` (default: all but windowslib) in place of the
# published ones (tests built by `sn-build all`), their library image in tmp/cache-ours, the report
# in tmp/sn-report-ours; compare with a plain `sn-report 1800`'s in tmp/sn-report.
lib-jar-report *modules: (lib-jars modules) lib-jars-report

# `lib-jar` of `modules` (default: all but windowslib), their jars beside the other published ones
# in tmp/libs-ours.
lib-jars *modules: fetch-libs fetch-scala-native
    cargo build -q --release -p scivolo-lower -p scivolo-nir-dump
    rm -rf tmp/libs-ours && mkdir -p tmp/libs-ours
    ln -s '{{ SCIVOLO_LIBS }}'/*.jar tmp/libs-ours/
    for m in {{ if modules == "" { NATIVE_JARS } else { modules } }}; do python3 scripts/lib-jar.py $m || exit 1; ln -sf '{{ justfile_directory() }}'/tmp/lib/$m/${m}_native0.5_3-*.jar tmp/libs-ours/; done

# `sn-report 1800` on the jars of tmp/libs-ours (`lib-jars`), as `lib-jar-report` runs it.
lib-jars-report: release
    SCIVOLO_LIBS='{{ justfile_directory() }}/tmp/libs-ours' SCIVOLO_CACHE='{{ justfile_directory() }}/tmp/cache-ours' \
        SCIVOLO_REPORT='{{ justfile_directory() }}/tmp/sn-report-ours' SCIVOLO_TIMEOUT=1800 scripts/sn-report.sh

# Compile Maven library `name` (sourcecode, geny, ujson, fansi, pprint, upickle, mainargs,
# fastparse, os-lib) from its modules' `-sources.jar` files file by file with `scivolo-aot -d`,
# compare their NIR with the published jars' and scala-cli's and run its tests/aot programs on
# jars with our NIR; results under tmp/srclib/<name>.
lib-source name: fetch-libs
    cargo build -q --release -p scivolo-aot -p scivolo-fetch -p scivolo-nir-dump
    python3 scripts/lib-source.py '{{ name }}'

# Compile Scala Native's library with Scala 3.9.0 (sbt, JDK; ADR 0046) into tmp/lib/sn,
# lib-compile's oracle in place of the published jars, which Scala 3.1.3 compiled.
lib-oracle: fetch-libs fetch-scala-native
    scripts/lib-oracle.sh

# Save lib-compile's results of `module` as the baseline whose worsened files it lists.
lib-baseline module:
    for m in {{ if module == "all" { LIB_MODULES } else { module } }}; do cp tmp/lib/$m/results.tsv tmp/lib/$m/baseline.tsv; done

# Save lib-compile's results of all modules as the baselines of `ci-lib` in tests/lib.
lib-baseline-ci:
    for m in {{ LIB_MODULES }}; do cp tmp/lib/$m/results.tsv tests/lib/$m.tsv; done

# List the files of native/ that differ from the C resources of Scala Native's jars,
# native/scivolo left out.
native-stale:
    python3 scripts/native-stale.py

# List the `pub fn`s of 30+ lines with at most one doc line and their total (`--per-crate`: one
# total per crate), tests left out.
doc-gaps *args:
    python3 scripts/doc_gaps.py {{ args }}

# Check function lengths and tuples in `pub fn` signatures against tests/style-baseline.tsv;
# `--update` re-records it.
style *args:
    python3 scripts/style_check.py {{ args }}

# Run a `.scala` or `.sc` file with call and instruction counts on stderr.
[no-cd]
script-profile file *args: release
    SCIVOLO_PROFILE=1 {{ justfile_directory() }}/target/release/scivolo {{ file }} {{ args }}

# Check out dotty's tests/run at the Scala version the VM runs into ref/scala3 (M4).
dotty-fetch:
    test -d ref/scala3 || (git clone -q --depth 1 --branch {{ SCALA }} --filter=blob:none --sparse https://github.com/scala/scala3 ref/scala3 && git -C ref/scala3 sparse-checkout set tests/run)

# Add dotty's compiler, TASTy format, library and REPL sources to ref/scala3.
dotty-sources: dotty-fetch
    git -C ref/scala3 sparse-checkout add compiler/src tasty/src library/src repl/src

# Add dotty's tests/run-macros to ref/scala3, for `just dotty-lower-report "" run-macros`.
dotty-macros: dotty-fetch
    git -C ref/scala3 sparse-checkout add tests/run-macros

# Fetch the reference checkouts into ref/: dotty 3.9.0's sources and tests (ref/scala3, ref/dotty),
# Scala Native 0.5.13 (ref/scala-native) and the library jars (ref/libs).
refs: dotty-sources dotty-macros syntax-fetch fetch-scala-native fetch-libs

# List each upstream file our licence notices name, with the files that port it (`pattern`: only
# those whose upstream file or one of ours matches); notices of another version than
# versions.env's on stderr.
port-map pattern="":
    python3 scripts/port_map.py '{{ pattern }}'

# List the ported upstream files that differ between the checkouts `from` and `to` under ref/
# (e.g. `scala-native-0.5.12 scala-native`), with the files that port them.
upstream-diff from to:
    python3 scripts/upstream_diff.py '{{ from }}' '{{ to }}'

# Compile dotty's tests/run (those whose names contain `filter`) to NIR under tmp/dotty.
dotty-build filter="": dotty-fetch
    python3 scripts/dotty-tests.py build {{ filter }}

# Run the compiled dotty tests; report.md and results.tsv under tmp/dotty.
dotty-report filter="": release
    python3 scripts/dotty-tests.py report {{ filter }}

# Run the dotty tests (default: all) through the Rust typer, the lowering and the VM, against
# the outcomes of dotty-report; lower-report.md and lower-results.tsv under tmp/dotty. `dir`
# another directory of dotty's tests (run-macros: `just dotty-macros`), reported in
# lower-report-<dir>.md and lower-results-<dir>.tsv.
dotty-lower-report filter="" dir="run": release
    cargo build -q --release -p scivolo-lower
    python3 scripts/dotty-lower.py '{{ filter }}' '{{ dir }}'

# Compile the dotty tests (default: all) with scivolo-jvm and run them on `java -Xverify:all`;
# jvm-report.md and jvm-results.tsv under tmp/dotty. `dir` another directory of dotty's tests
# (run-macros: `just dotty-macros`), reported in jvm-report-<dir>.md and jvm-results-<dir>.tsv.
# `libs` a directory of library jars (`just jvm-lib-jar`'s tmp/lib-jvm/scalalib/libs): typed and
# run against its scala-library jar, reported with the suffix `-library`; a jar: only run on it,
# suffix `-library-run`.
dotty-jvm-report filter="" dir="run" libs="":
    cargo build -q --release -p scivolo-jvm
    python3 scripts/dotty-tests.py jvm '{{ filter }}' '{{ dir }}' '{{ libs }}'

# Compile tests/programs (default: all) with scivolo-jvm, run them on `java -Xverify:all` and
# compare with their `.jvm.check` or else `.check`; programs-results.tsv and programs-report.md
# under tmp/jvm.
programs-jvm filter="": fetch-libs
    cargo build -q --release -p scivolo-jvm
    python3 scripts/programs_jvm.py '{{ filter }}'

# Record dotty's JVM output of tests/programs NAMES (default: those with a `.jvm.check`) in their
# `.jvm.check` (scala-cli 3.9.0).
programs-jvm-record *names: fetch-libs
    python3 scripts/programs_jvm.py --record {{ names }}

# Link the dotty tests failing in the VM as Scala Native binaries and run them, for dotty-report.
dotty-native filter="":
    python3 scripts/dotty-tests.py native {{ filter }}

# Link tests/programs (names containing `filter`) with Scala Native's toolchain against
# `lib-jar`'s jars (`ours`) or the published ones (`published`), run them and compare with their
# `.check`; results under tmp/lib-link/<mode>. With commit `since`, `published` links only the
# programs changed since and those checked by hand, all if the link's inputs changed.
lib-link mode="ours" filter="" since="": fetch-libs
    python3 scripts/lib-link.py '{{ mode }}' '{{ filter }}' '{{ since }}'

# Check out scala/scala's test/junit and testkit at the standard library Scala 3.9 builds on (M5).
m5-fetch:
    test -d ref/scala2 || (git clone -q --depth 1 --branch v2.13.18 --filter=blob:none --sparse https://github.com/scala/scala ref/scala2 && git -C ref/scala2 sparse-checkout set test/junit src/testkit)

# Compile scala/scala's JUnit tests, minus Scala Native's denylist, to NIR under tmp/m5.
m5-build: m5-fetch fetch-scala-native
    python3 scripts/m5-tests.py build

# Run the M5 test classes (those whose names contain `filter`) in the VM; report under tmp/m5.
m5-report filter="": release
    python3 scripts/m5-tests.py report {{ filter }}

# Check out dotty 3.9.0's parser sources, tests/pos, tests/neg and the spec into ref/dotty (#15).
syntax-fetch:
    test -d ref/dotty || (git clone -q --depth 1 --branch {{ SCALA }} --filter=blob:none --sparse https://github.com/scala/scala3 ref/dotty && git -C ref/dotty sparse-checkout set compiler/src/dotty/tools/dotc/parsing compiler/src/dotty/tools/dotc/ast compiler/src/dotty/tools/dotc/util compiler/src/dotty/tools/dotc/config tests/pos tests/neg docs/_spec docs/_docs/reference)

# Record dotty's tokens, trees or desugared trees (`mode`) for tests/pos and tests/neg under
# tmp/syntax (JVM).
syntax-oracle mode="trees" filter="": syntax-fetch
    python3 scripts/syntax-tests.py {{ mode }} oracle {{ filter }}

# Compare the Rust scanner, parser or desugaring with the recorded output; report.md and results.tsv
# under tmp/syntax/3.9.0/<mode>.
syntax-report mode="trees" filter="":
    cargo build -q --release -p scivolo-syntax
    python3 scripts/syntax-tests.py {{ mode }} report {{ filter }}

# The difference between dotty's and the Rust output of `mode` for one file.
syntax-diff mode path:
    cargo build -q --release -p scivolo-syntax
    python3 scripts/syntax-tests.py {{ mode }} diff {{ path }}

# Record dotty's desugared trees of the golden tests in crates/syntax/tests/desugar (JVM).
desugar-checks:
    python3 scripts/syntax-tests.py desugar checks crates/syntax/tests/desugar

# Record dotty's typed trees of tests/programs and tests/pos under tmp/typer (JVM).
typer-oracle filter="": syntax-fetch
    python3 scripts/typer-tests.py oracle {{ filter }}

# Compare the Rust typer, typing against the JDK, with the recorded typed trees; report.md and
# results.tsv under tmp/typer/3.9.0, and tests/programs typed against Scala Native's javalib in
# results-native.tsv.
typer-report filter="":
    cargo build -q --release -p scivolo-typer
    python3 scripts/typer-tests.py report {{ filter }}

# Read every TASTy file of `jar` whole, against the library and the colon-separated jars `cp`, as
# `-from-tasty` reads it; count the files read and refused and the member bodies refused, by
# reason. One line per file in tmp/from-tasty/<jar name>.tsv. Not in `ci`.
from-tasty-report jar cp="":
    cargo build -q --release -p scivolo-typer
    mkdir -p tmp/from-tasty
    target/release/scivolo-from-tasty '{{ jar }}' --cp '{{ cp }}' --list > "tmp/from-tasty/$(basename '{{ jar }}' .jar).tsv"
    grep -v '\.tasty	' "tmp/from-tasty/$(basename '{{ jar }}' .jar).tsv"

# Compile `file` with scivolo-jvm into tmp/jvm-dep/<file name> against dependency `dep`
# (`org:name_3:version`, fetched by scivolo-fetch with its dependencies).
jvm-dep dep file:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -q --release -p scivolo-jvm -p scivolo-fetch
    jars=$(target/release/scivolo-fetch '{{ dep }}')
    args=(); while IFS= read -r j; do args+=(--cp "$j"); done <<< "$jars"
    out=tmp/jvm-dep/$(basename '{{ file }}' .scala); rm -rf "$out"
    target/release/scivolo-jvm "${args[@]}" -d "$out" '{{ file }}'

# Compile Scala files `files` with scivolo-jvm against the colon-separated class paths in the
# comma-separated files `cp_files` (e.g. sbt's `export Test/dependencyClasspath`), in order, into
# tmp/jvm-cp/.
[positional-arguments]
jvm-cp cp_files +files:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -q --release -p scivolo-jvm
    args=(); IFS=, read -ra cp_files <<< "$1"
    for f in "${cp_files[@]}"; do
        IFS=: read -ra entries < "$f"; for j in "${entries[@]}"; do args+=(--cp "$j"); done
    done
    shift
    rm -rf tmp/jvm-cp
    target/release/scivolo-jvm "${args[@]}" -d tmp/jvm-cp "$@"

# Compile tests/from-tasty-libs with scivolo-jvm against the JVM-only jars of play-json 3.0.6,
# upickle 4.4.3, slick 3.6.1, tapir 1.14.2 and munit 1.3.6 (scivolo-fetch), their macros lowered from TASTy
# in a fresh cache, and run each on `java -Xverify:all` against what dotty prints. Needs the network
# on first use. Not in `ci`.
from-tasty-libs:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -q --release -p scivolo-jvm -p scivolo-fetch
    rm -rf tmp/from-tasty-libs && mkdir -p tmp/from-tasty-libs
    export SCIVOLO_CACHE={{ justfile_directory() }}/tmp/from-tasty-libs/cache
    status=0
    check() {
        local name=$1 main=$2 dep=$3 expected=$4
        local cp; cp=$(SCIVOLO_MAVEN_CACHE={{ justfile_directory() }}/tmp/cache/maven target/release/scivolo-fetch --classpath $dep)
        local entries args=(); IFS=: read -ra entries <<< "$cp"; for j in "${entries[@]}"; do args+=(--cp "$j"); done
        local start; start=$(date +%s)
        target/release/scivolo-jvm "${args[@]}" -d "tmp/from-tasty-libs/$name" "tests/from-tasty-libs/$name.scala"
        local cold=$(( $(date +%s) - start ))
        local got; got=$(java -Xverify:all -cp "tmp/from-tasty-libs/$name:$cp" "$main")
        if [ "$got" = "$(printf '%b' "$expected")" ]; then echo "$name: ok (${cold}s cold)"; else echo "$name: got $got"; status=1; fi
    }
    check json jsonMain org.playframework:play-json_3:3.0.6 '{"a":1,"b":"x"}'
    check jsonoption optionalMain org.playframework:play-json_3:3.0.6 '{"a":1,"b":"x"}\n{"a":2}'
    check upickle UpickleMain com.lihaoyi:upickle_3:4.4.3 \
        '{"name":"Ann","age":30,"addresses":[{"city":"Berlin","zip":"10115"},{"city":"Rome","zip":null}]}\ntrue\n[{"$type":"Circle","r":1.5},{"$type":"Rect","w":1,"h":2}]\nMap(a -> List(1, 2), b -> List())\n65'
    check slick SlickMain 'com.typesafe.slick:slick_3:3.6.1 com.h2database:h2:2.3.232 org.slf4j:slf4j-nop:2.0.17' \
        'Vector((French,0), (Colombian,3))'
    check tapir TapirMain com.softwaremill.sttp.tapir:tapir-core_3:1.14.2 \
        'Some(SName(.Person,List()))\nList(name, age, addresses)'
    check munit MunitMain org.scalameta:munit_3:1.3.6 '  xs: List[Int] = List(\ntrue'
    echo "cache: $(du -sh "$SCIVOLO_CACHE/tasty-nir" | cut -f1)"
    exit $status

# Type tests/programs, tests/pos and tests/neg (those whose paths contain `filter`) with errors
# taking precedence over unsupported constructs, and list the false errors: those at an offset
# where dotty reports none (neg: by typer-oracle's output). Results in tmp/typer/3.9.0/stress.tsv.
# Not in `ci`, which lacks ref/dotty and the oracle output: about 1.5 min for tests/pos and
# 2.5 min for all on 12 cores.
typer-stress filter="":
    cargo build -q --release -p scivolo-typer
    python3 scripts/typer-tests.py stress {{ filter }}

# Compile dotty's tests/neg (names containing `filter`) with scivolo-jvm and compare the errors with
# their `// error` markers; rows in tmp/neg-oracle/results.tsv (baseline: tests/neg-oracle/neg.tsv).
# tests/neg-oracle/accepted.tsv gives an accepted test its outcome. Fails on an accepted test it does
# not list, on a row of a test not accepted and, without `filter`, on a row other than in neg.tsv (outcome, and the detail of missing errors and errors elsewhere).
neg-oracle filter="": fetch-libs syntax-fetch
    cargo build -q --release -p scivolo-jvm
    python3 scripts/neg_oracle.py '{{ filter }}'

# Save the typer report's results (default: the latest) as the baseline of typer-progress.
typer-baseline from=("tmp/typer/" + SCALA + "/results.tsv"):
    cp {{ from }} tmp/typer/baseline.tsv

# Run the typer report and list the files that changed outcome against the baseline.
typer-progress: typer-report
    bash scripts/typer-progress.sh

# Before a refactor that must not change behaviour: record the outcomes of the oracles (default:
# all) under tmp/snapshot. `typer` (typer-report), `lower` (dotty-lower-report), `tokens`,
# `trees` and `desugar` (syntax-report), `lib` (lib-compile all), and `programs`: each test
# program's result in the release VM against its `.check` file, as `just check` runs it, with a
# hash of its output.
# An oracle whose recorded dotty output or checkout is missing is skipped; its old snapshot stays.
snapshot *oracles: release
    cargo build -q --release -p scivolo-typer -p scivolo-lower -p scivolo-syntax -p scivolo-nir-dump
    python3 scripts/snapshot.py record {{ oracles }}

# After the refactor: rerun the oracles, list the rows that differ from the snapshot as worsened,
# improved and other changes, and fail on any of them, on a skipped oracle that has a snapshot,
# and when no oracle was compared.
snapshot-check *oracles: release
    cargo build -q --release -p scivolo-typer -p scivolo-lower -p scivolo-syntax -p scivolo-nir-dump
    python3 scripts/snapshot.py check {{ oracles }}

# After a feature: list the rows that differ from the snapshot like `snapshot-check`, without
# failing on them.
snapshot-diff *oracles: release
    cargo build -q --release -p scivolo-typer -p scivolo-lower -p scivolo-syntax -p scivolo-nir-dump
    python3 scripts/snapshot.py diff {{ oracles }}

# Run the oracles of the JVM, Scala.js and native executable backends (default: all, see
# scripts/conformance.py) and compare them with their baselines tests/conformance/ORACLE.tsv: fails
# on any changed row (worsened, improved or other) and on a row not as dotty's without a note.
conformance *oracles:
    python3 scripts/conformance.py check {{ oracles }}

# Rewrite the baselines of `oracles` from a run, keeping the notes of unchanged rows.
conformance-record +oracles:
    python3 scripts/conformance.py record {{ oracles }}

# In a linked worktree (e.g. an agent's): link the main checkout's ref/ and copy the oracle data
# the snapshots read from its tmp/.
worktree-setup:
    #!/usr/bin/env bash
    set -eu
    main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
    if [ "$main" = "$PWD" ]; then echo "the main checkout needs no setup"; exit 0; fi
    [ -e ref ] || ln -s "$main/ref" ref
    for f in tmp/typer/{{ SCALA }}/expected.txt tmp/dotty/{{ SCALA }}-{{ NATIVE }}/results.tsv; do
        if [ -f "$main/$f" ]; then mkdir -p "$(dirname "$f")"; cp "$main/$f" "$f"
        else echo "not in the main checkout: $f"; fi
    done
    [ -d ref/scala3 ] || echo "not in the main checkout: ref/scala3 (just dotty-fetch there)"

# Format, run the gates, commit every change not ignored with message `msg` and push the branch.
ship msg: fmt gates lint-msrv
    git add -A
    git status --short
    git commit -q -m {{ quote(msg) }}
    git push -q -u origin HEAD

# On a clean main: set the workspace version to `version`, commit it and tag it `v<version>`.
# Pushes nothing.
new-release version:
    #!/usr/bin/env bash
    set -euo pipefail
    v={{ quote(version) }}
    num='(0|[1-9][0-9]*)'
    pre="($num|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
    [[ "$v" =~ ^$num\.$num\.$num(-$pre(\.$pre)*)?$ ]] || { echo "not a version: $v"; exit 1; }
    [ "$(git branch --show-current)" = main ] || { echo "not on main"; exit 1; }
    [ -z "$(git status --porcelain)" ] || { echo "the working tree is not clean"; exit 1; }
    if git rev-parse -q --verify "refs/tags/v$v" > /dev/null; then echo "tag v$v exists"; exit 1; fi
    trap 'git checkout -q -- Cargo.toml Cargo.lock README.md; echo "release failed; files restored"' ERR
    perl -pi -e '$s = /^\[workspace\.package\]/ ? 1 : /^\[/ ? 0 : $s;
        s/^version = "[^"]*"/version = "'"$v"'"/ if $s' Cargo.toml
    grep -q "^version = \"$v\"$" Cargo.toml || { echo "no workspace version in Cargo.toml"; false; }
    perl -pi -e 's/^Welcome to Scivolo \S+/Welcome to Scivolo '"$v"'/;
        s/"sbt-scivolo" % "[^"]*"/"sbt-scivolo" % "'"$v"'"/; s/scivolo-[0-9]\S*?-(macos|linux)/scivolo-'"$v"'-$1/' README.md
    for s in "Welcome to Scivolo $v " "\"sbt-scivolo\" % \"$v\"" "scivolo-$v-macos"; do
        grep -qF "$s" README.md || { echo "README.md lacks: $s"; false; }
    done
    cargo update -q --workspace
    git commit -q -am "Release $v"
    trap - ERR
    git tag -a "v$v" -m "scivolo $v"
    echo "created commit \"Release $v\" and tag v$v"

# Print REPL transcripts (default: tests/repl) as Scala 3.9's REPL answers their inputs (JVM);
# with `--write` first, rewrite each file instead.
repl-oracle *files:
    f="{{ files }}"; [ -z "$f" -o "$f" = "--write" ] && f="$f $(ls tests/repl/*.check)"; \
    scala-cli --power run --server=false --quiet --workspace tmp/repl-oracle-ws scripts/repl-oracle -- $f

# Rewrite completion corpora (default: tests/repl-completion) with the labels Scala 3.9's REPL
# lists on Tab (JVM, JDK 21).
completion-oracle *files:
    f="{{ files }}"; [ -z "$f" ] && f=$(ls tests/repl-completion/*.tab); \
    scala-cli --power run --server=false --quiet --workspace tmp/completion-oracle-ws scripts/completion-oracle -- $f

# Record dotty's highlighting of tests/highlight/cases.txt in cases.check (JVM).
highlight-oracle:
    mkdir -p tmp
    scala-cli --power run --server=false --quiet --workspace tmp/highlight-oracle-ws scripts/highlight-oracle -- tests/highlight/cases.txt > tmp/highlight-cases.check
    mv tmp/highlight-cases.check tests/highlight/cases.check

# Record dotty's typed trees of the golden tests in crates/typer/tests/typed, and its `Inlined`
# trees after the `inlining` phase of those in crates/typer/tests/inlined and
# crates/macros/tests/inlined (JVM).
typer-checks:
    python3 scripts/typer-tests.py checks crates/typer/tests/typed
    python3 scripts/typer-tests.py checks crates/typer/tests/typed/jvm
    python3 scripts/typer-tests.py checks crates/typer/tests/inlined
    python3 scripts/typer-tests.py checks crates/macros/tests/inlined

# The directories whose files `golden-check` records from dotty.
golden_dirs := "crates/syntax/tests/desugar crates/typer/tests/typed crates/typer/tests/inlined crates/macros/tests/inlined tests/highlight tests/repl-completion tests/repl tests/zinc tests/programs"

# REPL transcripts that hold our refusals and commands, or stack traces deeper under the oracle.
repl_curated := "commands exceptions import-history robustness shadowing unit-results unsupported warning-order"

# Re-record on JDK 21 the files recorded from dotty (desugared, typed and inlined trees,
# highlighting, completion, REPL transcripts but `repl_curated`, Zinc's dependencies, the programs'
# `.jvm.check`) and fail on a difference from the committed ones.
golden-check:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p tmp/golden
    export JAVA_HOME=$(scala-cli run --server=false --quiet --jvm 21 --workspace tmp/golden/ws \
        -e 'println(System.getProperty("java.home"))')
    export PATH="$JAVA_HOME/bin:$PATH"
    java -version
    just desugar-checks
    just typer-checks
    just highlight-oracle
    just completion-oracle
    just zinc-deps-record
    just programs-jvm-record
    repl=""
    for f in tests/repl/*.check; do
        [[ " {{ repl_curated }} " == *" $(basename "$f" .check) "* ]] || repl="$repl $f"
    done
    just repl-oracle --write $repl
    changed=$(git status --porcelain -- {{ golden_dirs }})
    [ -z "$changed" ] || { echo "$changed"; git diff -- {{ golden_dirs }}; exit 1; }

# The difference between dotty's and the Rust typed trees of one file.
typer-diff path:
    cargo build -q --release -p scivolo-typer
    python3 scripts/typer-tests.py diff {{ path }}

# Type Scala files with dotty's oracle and the Rust typer, and compare the typed trees.
typer-compare +files:
    cargo build -q --release -p scivolo-typer
    python3 scripts/typer-compare.py {{ files }}

# The Rust typer's typed trees of Scala files, or why they fall back.
typer-dump +files:
    #!/usr/bin/env bash
    set -eu
    cargo build -q --release -p scivolo-typer
    mkdir -p tmp
    list=tmp/typer-dump-{{ uuid() }}.list
    trap 'rm -f "$list"' EXIT
    printf '%s\n' {{ files }} > "$list"
    target/release/scivolo-typer-dump --list "$list"

# Lower a Scala file through the Rust frontend into NIR files in tmp/lowered/<file name>.
lower file:
    cargo build -q --release -p scivolo-lower
    target/release/scivolo-lower {{ file }} tmp/lowered/$(basename {{ file }} .scala)

# Lower a Scala file through the Rust frontend and run its `main` (default: the file name) in
# the release VM, stopped after `SCIVOLO_TIMEOUT` seconds (default 60).
lower-run file main="": release (lower file)
    m="{{ main }}"; [ -z "$m" ] && m=$(basename {{ file }} .scala); \
    SCIVOLO_TIMEOUT=${SCIVOLO_TIMEOUT:-60} target/release/scivolo --cp tmp/lowered/$(basename {{ file }} .scala) $m

# Compile a Scala file with scala-cli (Scala 3.9.0, JVM) into tmp/jvm/<file name>/ref, its source
# paths relative to the repository, as scivolo-jvm writes them.
jvm-fixture file:
    n=$(basename {{ file }} .scala); rm -rf tmp/jvm/$n/ref; \
    scala-cli --power compile -S {{ SCALA }} --server=false --quiet --workspace tmp/jvm/$n/ws \
        -O -sourceroot -O {{ justfile_directory() }} -d tmp/jvm/$n/ref {{ file }}

# Record the dependencies and used names dotty 3.9.0 reports to sbt's Zinc for the sources of
# each directory of tests/zinc (default: all) into its expected.tsv, as scivolo-jvm's
# `--zinc-api` records; the sources of its `lib` directory compiled before, on the class path.
zinc-deps-record *cases:
    #!/usr/bin/env bash
    set -euo pipefail
    cases="{{ cases }}"; [ -z "$cases" ] && cases=$(ls tests/zinc)
    for c in $cases; do
        files=$(find tests/zinc/$c -maxdepth 1 \( -name '*.scala' -o -name '*.java' \) | sort)
        rm -rf tmp/zinc-deps/$c; mkdir -p tmp/zinc-deps/$c/out tmp/zinc-deps/$c/lib
        if [ -d tests/zinc/$c/lib ]; then
            scala-cli --power compile -S {{ SCALA }} --server=false --quiet --workspace tmp/zinc-deps/ws \
                -d tmp/zinc-deps/$c/lib tests/zinc/$c/lib
        fi
        scala-cli --power run --server=false --quiet --workspace tmp/zinc-deps/ws scripts/zinc-deps/Record.scala \
            -- tests/zinc/$c/expected.tsv -usejavacp -cp tmp/zinc-deps/$c/lib -d tmp/zinc-deps/$c/out $files
    done

# Compile a Scala file with scivolo-jvm into tmp/jvm/<file name>/out.
jvm-build file:
    cargo build -q --release -p scivolo-jvm
    n=$(basename {{ file }} .scala); rm -rf tmp/jvm/$n/out; target/release/scivolo-jvm -d tmp/jvm/$n/out {{ file }}

# Compare the class files of jvm-build with jvm-fixture's through javap; fails on a difference.
jvm-check file: (jvm-fixture file) (jvm-build file)
    python3 scripts/jvm_check.py tmp/jvm/$(basename {{ file }} .scala)/ref tmp/jvm/$(basename {{ file }} .scala)/out

# Compare dotty's SemanticDB file of each Scala file under PATHS with scivolo-jvm's, one compile
# per file; options `--platform js|native` (scivolo-js, scivolo-aot -d), `--fields N,N` (default:
# the whole file), `--text`. Shows metap's diff.
semanticdb-cmp *args:
    cargo build -q --release -p scivolo-jvm -p scivolo-js -p scivolo-aot
    python3 scripts/semanticdb_cmp.py {{ args }}

# Record dotty's SemanticDB files of tests/semanticdb for crates/jvm/tests/semanticdb.rs.
semanticdb-record:
    python3 scripts/semanticdb_cmp.py --record tests/semanticdb

# Run jvm-check over tests/programs and tests/jvm (default: all; FILTER a substring of
# `suite/program`) into tmp/jvm-check: programs same / differ, class files by first change.
jvm-check-report filter="": fetch-libs
    cargo build -q --release -p scivolo-jvm
    python3 scripts/jvm_check_report.py '{{ filter }}'

# The Scala.js version of the libraries scivolo-js compiles against and of the linker (versions.env).
scalajs_version := env("UPSTREAM_SCALAJS")

# The scala-js-cli scala-cli 1.14.0 loads for `--js`: it finds none of 1.23.0.
scalajs_cli_version := "1.22.0"

# Compile a Scala file, or the Scala files of a directory, with dotty for Scala.js into
# tmp/js/<out, else the file or directory name>/ref, against the class path directory `cp` if
# given, its source URIs relative to the repository, as scivolo-js writes them.
js-fixture file cp="" out="":
    n={{ if out == "" { file_stem(file) } else { out } }}; rm -rf tmp/js/$n/ref; \
    scala-cli --power compile -S {{ SCALA }} --js --js-version {{ scalajs_version }} \
        --js-cli-version {{ scalajs_cli_version }} --server=false --quiet \
        --workspace tmp/js/$n/ws -O -scalajs-mapSourceURI:file://{{ justfile_directory() }}/ \
        {{ if cp == "" { "" } else { "--jar " + cp } }} -d tmp/js/$n/ref {{ file }}

# Copy js-fixture's .sjsir files of the program tests/js/`name` (its Scala files), else
# tests/jvm/`name`, into tests/js/`name`/sjsir, the bytes the tests expect of scivolo-js. A
# program with a library in tests/js/`name`/lib is compiled against dotty's output of it, whose
# .sjsir files go to sjsir too and whose TASTy goes to tests/js/`name`/tasty.
js-expect name:
    #!/usr/bin/env bash
    set -euo pipefail
    src=tests/js/{{ name }}
    ls "$src"/*.scala >/dev/null 2>&1 || src=tests/jvm/{{ name }}
    rm -rf tests/js/{{ name }}/sjsir tests/js/{{ name }}/tasty
    if [ -d "$src/lib" ]; then
        just js-fixture "$src/lib" "" {{ name }}-lib
        just js-fixture "$(ls "$src"/*.scala | tr '\n' ' ')" tmp/js/{{ name }}-lib/ref {{ name }}
        rsync -a -m --include='*/' --include='*.sjsir' --exclude='*' tmp/js/{{ name }}-lib/ref/ tests/js/{{ name }}/sjsir/
        rsync -a -m --include='*/' --include='*.tasty' --exclude='*' tmp/js/{{ name }}-lib/ref/ tests/js/{{ name }}/tasty/
    else
        just js-fixture "$src"
    fi
    rsync -a -m --include='*/' --include='*.sjsir' --exclude='*' tmp/js/{{ name }}/ref/ tests/js/{{ name }}/sjsir/

# Compile a Scala file, or the Scala files of a directory, with scivolo-js into
# tmp/js/<file or directory name>/out, against the jars its `<name>.cp` lists (of ref/libs, or a
# path from the repository root), its source URIs relative to the repository as js-fixture's.
js-build file:
    cargo build -q --release -p scivolo-js
    n=$(basename {{ file }} .scala); rm -rf tmp/js/$n/out; \
    if [ -d {{ file }} ]; then fs=$(ls {{ file }}/*.scala); cp={{ file }}/$n.cp; else fs={{ file }}; cp=$(dirname {{ file }})/$n.cp; fi; \
    jars=$([ -f $cp ] && sed -e '/\//!s|^|ref/libs/|' -e 's|^|--cp |' $cp || true); \
    target/release/scivolo-js $jars --scalac-option=-scalajs-mapSourceURI:file://{{ justfile_directory() }}/ \
        -d tmp/js/$n/out $fs

# Compare the Scala.js IR of js-build with js-fixture's, byte for byte, and print the printed
# IR's differences; fails on a difference.
js-check file: (js-fixture file) (js-build file)
    #!/usr/bin/env bash
    set -euo pipefail
    n=$(basename {{ file }} .scala)
    ref=tmp/js/$n/ref out=tmp/js/$n/out
    diff <(cd $ref && find . -name '*.sjsir' | sort) <(cd $out && find . -name '*.sjsir' | sort)
    failed=0
    for f in $(cd $ref && find . -name '*.sjsir' | sort); do
        if ! cmp -s $ref/$f $out/$f && ! just js-same "$ref/$f" "$out/$f" 2>/dev/null; then
            echo "differs: $f"; failed=1
            diff <(just js-print "$ref/$f" 2>/dev/null | tail -n +2) <(just js-print "$out/$f" 2>/dev/null | tail -n +2) || true
        fi
    done
    exit $failed

# Download the Scala.js linker scala-js-ld into tmp/tools.
fetch-scala-js-ld:
    scripts/fetch-scala-js-ld.sh >/dev/null

# Link js-build's Scala.js IR of `file` with the Scala.js libraries into
# tmp/js/<file or directory name>/js/main.js, which runs `main`'s `main` method; `mode` is fast
# (fastLinkJS) or full (fullLinkJS, through Closure). The IR is checked first.
js-link file main mode="fast": fetch-libs (js-build file)
    n=$(basename {{ file }} .scala); rm -rf tmp/js/$n/js; mkdir -p tmp/js/$n/js; \
    $(scripts/fetch-scala-js-ld.sh) -q -c --noStdlib {{ if mode == "full" { "-u" } else { "-f" } }} \
        -z tmp/js/$n/js -mm {{ main }}.main tmp/js/$n/out ref/libs/scalajs-javalib-{{ scalajs_version }}.jar \
        ref/libs/scalajs-library_2.13-{{ scalajs_version }}.jar ref/libs/scalajs-scalalib_2.13-{{ SCALA }}.jar

# Run js-link's program under node and compare its output with tests/js/<name>/<name>.check if
# there is one (where Scala.js prints otherwise, e.g. `6.0` as `6`), else with the file's `.check`.
js-run file main mode="fast": (js-link file main mode)
    #!/usr/bin/env bash
    set -euo pipefail
    f={{ file }}
    n=$(basename "$f" .scala)
    check=tests/js/$n/$n.check
    if [ ! -f "$check" ]; then
        if [ -d "$f" ]; then check="$f/$(basename "$f").check"; else check="${f%.scala}.check"; fi
    fi
    node tmp/js/$n/js/main.js | diff - "$check"

# Compile dotty's tests/neg-scalajs (names containing `filter`; fetched into
# ref/scala3-tests/neg-scalajs) with scivolo-js and compare its errors with their `// error`
# markers and `.check` files; results in tmp/js/neg-scalajs/results.tsv.
neg-scalajs-report filter="": fetch-libs
    cargo build -q --release -p scivolo-js
    python3 scripts/neg_scalajs.py ref/scala3-tests/neg-scalajs target/release/scivolo-js '{{ filter }}'

# Compile dotty's tests/run (names containing `filter`) with scivolo-js, honouring their
# `// scalajs:` markers, link them in `mode` (fast or full), run them under node and compare with
# their `.check`; dotty-results-<mode>.tsv and dotty-report-<mode>.md under tmp/js.
dotty-js-report filter="" mode="fast": fetch-libs
    cargo build -q --release -p scivolo-js
    python3 scripts/dotty_js.py '{{ filter }}' {{ mode }} $(scripts/fetch-scala-js-ld.sh) \
        ref/libs/scalajs-javalib-{{ scalajs_version }}.jar ref/libs/scalajs-library_2.13-{{ scalajs_version }}.jar \
        ref/libs/scalajs-scalalib_2.13-{{ SCALA }}.jar

# Compile the Scala.js 1.23.0 test suite (fetched into tmp/scala-js-1.23.0) with scivolo-js and
# with dotty 3.9.0 (`dotty=cached`: dotty's rows of the last run), link each with a JUnit runner,
# run its test classes under node; files.tsv, classes.tsv and report.md under tmp/js/sjs-suite.
sjs-suite-report dotty="fresh": fetch-libs
    cargo build -q --release -p scivolo-js
    nice python3 scripts/sjs_suite.py $(scripts/fetch-scala-js-suite.sh) $(scripts/fetch-scala-js-ld.sh) \
        ref/libs/scalajs-javalib-{{ scalajs_version }}.jar ref/libs/scalajs-library_2.13-{{ scalajs_version }}.jar \
        ref/libs/scalajs-scalalib_2.13-{{ SCALA }}.jar ref/libs/scalajs-junit-test-runtime_2.13-{{ scalajs_version }}.jar \
        ref/libs/scalajs-test-interface_2.13-{{ scalajs_version }}.jar {{ if dotty == "cached" { "--dotty-cached" } else { "" } }}

# Compile tests/programs (names containing `filter`) with scivolo-js, link them in `mode` (fast or
# full), run them under node and compare with their `.check`, and each that does not pass with
# dotty's Scala.js output of it; results under tmp/js.
programs-js filter="" mode="fast": fetch-libs
    cargo build -q --release -p scivolo-js
    python3 scripts/programs_js.py '{{ filter }}' {{ mode }} $(scripts/fetch-scala-js-ld.sh) \
        ref/libs/scalajs-javalib-{{ scalajs_version }}.jar ref/libs/scalajs-library_2.13-{{ scalajs_version }}.jar \
        ref/libs/scalajs-scalalib_2.13-{{ SCALA }}.jar

# Record what the program tests/js/`name` (its Scala files), else tests/jvm/`name`, prints when
# dotty compiles it for Scala.js (js-fixture), linked by scala-js-ld and run under node, as
# tests/js/`name`/`name`.check; `main` its object.
js-dotty-check name main: fetch-libs
    #!/usr/bin/env bash
    set -euo pipefail
    src=tests/js/{{ name }}
    ls "$src"/*.scala >/dev/null 2>&1 || src=tests/jvm/{{ name }}
    just js-fixture "$src"
    rm -rf tmp/js/{{ name }}/refjs; mkdir -p tmp/js/{{ name }}/refjs tests/js/{{ name }}
    $(scripts/fetch-scala-js-ld.sh) -q -c --noStdlib -f -z tmp/js/{{ name }}/refjs -mm {{ main }}.main \
        tmp/js/{{ name }}/ref ref/libs/scalajs-javalib-{{ scalajs_version }}.jar \
        ref/libs/scalajs-library_2.13-{{ scalajs_version }}.jar ref/libs/scalajs-scalalib_2.13-{{ SCALA }}.jar
    node tmp/js/{{ name }}/refjs/main.js > tmp/js/{{ name }}/refjs/{{ name }}.check
    mv tmp/js/{{ name }}/refjs/{{ name }}.check tests/js/{{ name }}/{{ name }}.check

# Print the Scala.js IR files (or the .sjsir files in directories) `paths` as Scala.js prints them.
[positional-arguments]
js-print +paths:
    scala-cli run --server=false --quiet --workspace tmp/js/ws scripts/sjsir.scala -- print "$@"

# Fail unless Scala.js IR files `a` and `b` hold the same class but for the orders dotty takes from
# hash sets of member names (static forwarders, exported members of Scala classes).
js-same a b:
    scala-cli run --server=false --quiet --workspace tmp/js/ws scripts/sjsir.scala -- same {{ a }} {{ b }}

# Fail unless the Scala.js IR files in `paths` are what Scala.js's serializer and hasher write.
[positional-arguments]
js-ir-check +paths:
    scala-cli run --server=false --quiet --workspace tmp/js/ws scripts/sjsir.scala -- check "$@"

# Compile Scala's library (`module`: scalalib) file by file with scivolo-jvm (the files whose paths
# contain `filter`) and compare each class file through javap with dotty's, which compiles the
# whole library once with its options but without the optimizer.
jvm-lib-compile module filter="": fetch-libs
    cargo build -q --release -p scivolo-jvm
    python3 scripts/jvm_lib_compile.py '{{ module }}' '{{ filter }}'

# Make the last jvm-lib-compile results the baseline later runs list worse files against.
jvm-lib-baseline module="scalalib":
    cp tmp/lib-jvm/{{ module }}/results.tsv tmp/lib-jvm/{{ module }}/baseline.tsv

# Pack the last full jvm-lib-compile's class files and TASTy into tmp/lib-jvm/<module>/libs as the
# published scala-library jar is laid out (ADR 0123), for `just dotty-jvm-report "" run <libs>`.
jvm-lib-jar module="scalalib":
    python3 scripts/jvm_lib_jar.py '{{ module }}'

# Compile Scala 3's compiler with scivolo-jvm in one run against its dependencies (not its
# published jar), its Java sources with javac, pack the class files into
# tmp/compiler-jar/scala3-compiler_3-3.9.0.jar and verify them on `java -Xverify:all` (#223).
compiler-jar:
    cargo build -q --release -p scivolo-jvm
    python3 scripts/compiler_jar.py

# Build Scala 3.9.0's library and compiler from their sources with scivolo-jvm and run hello
# world with the new compiler (examples/bootstrap-scala-compiler, #330); work files in tmp/bootstrap.
bootstrap *args: fetch-libs
    cargo build -q --release -p scivolo-jvm
    python3 examples/bootstrap-scala-compiler/bootstrap.py --scivolo-jvm target/release/scivolo-jvm --work tmp/bootstrap {{ args }}

# Compile dotty's tests/run (those whose names contain `filter`) with the published compiler jar
# and with compiler-jar's, run them on the JVM and compare; dotty-run.md under tmp/compiler-jar.
dotty-compiler-report filter="":
    python3 scripts/dotty_compiler.py '{{ filter }}'

# Compile dotty's tests/`dir` (run or run-macros; those whose names contain `filter`) with the
# published compiler jar and with bootstrap's jars on its library of `stage` (1 or 2), run them on
# the JVM and compare; dotty-run.md under tmp/bootstrap/report/DIR-STAGE (#368).
bootstrap-report filter="" dir="run" stage="1": fetch-libs dotty-macros
    python3 scripts/dotty_compiler.py --jars tmp/bootstrap/jars --dir {{ dir }} --work tmp/bootstrap/report/{{ dir }}-{{ stage }} \
        {{ if stage == "2" { "--library tmp/bootstrap/jars/scala-library-stage2-" + SCALA + ".jar" } else { "" } }} '{{ filter }}'

# Compile dotty's tests/run and tests/programs with scala-cli 3.9.0 against jvm-lib-jar's jar as
# their Scala library, and tests/jvm/tastylib's users against scivolo-jvm's output, and run them
# (the cases whose names contain `filter`); users-report.md under tmp/lib-jvm/scalalib.
jvm-lib-users filter="":
    cargo build -q --release -p scivolo-jvm
    python3 scripts/dotty_users.py '{{ filter }}'

# Read the TASTy files of jvm-build through dotty's TASTy inspector and print their trees.
jvm-inspect file: (jvm-build file)
    scala-cli run --server=false --quiet --workspace tmp/jvm/inspect scripts/tasty-inspect.scala -- \
        $(find tmp/jvm/$(basename {{ file }} .scala)/out -name '*.tasty' | sort)

# Compare the TASTy files of jvm-build with jvm-fixture's by meaning (ADR 0153), printing a diff by
# dotty's TastyPrinter of those that differ; fails on a difference.
jvm-tasty file: (jvm-fixture file) (jvm-build file)
    python3 scripts/jvm-tasty.py tmp/jvm/$(basename {{ file }} .scala)/ref tmp/jvm/$(basename {{ file }} .scala)/out

# Compile a Scala file with scivolo-jvm and run its `main` (default: the file name capitalized) on
# `java -Xverify:all` in the en-US locale; compare its output with the `.check` file beside it, if any.
jvm-run file main="": (jvm-build file)
    #!/usr/bin/env bash
    set -euo pipefail
    n=$(basename {{ file }} .scala); m="{{ main }}"
    [ -z "$m" ] && m=$(echo "$n" | awk '{ print toupper(substr($0, 1, 1)) substr($0, 2) }')
    out=$(java -Xverify:all -Duser.language=en -Duser.country=US -cp tmp/jvm/$n/out:ref/libs/scala-library-{{ SCALA }}.jar "$m")
    echo "$out"
    check={{ without_extension(file) }}.check
    if [ -f "$check" ]; then diff <(echo "$out") "$check"; fi

# Run Scala Native test classes whose names contain the arguments (`-part` excludes).
sn-run *filters: release
    scripts/sn-run.sh {{ filters }}

# The per-group Scala Native test report, each group stopped after `timeout` seconds.
sn-report timeout="300": release
    SCIVOLO_TIMEOUT={{ timeout }} scripts/sn-report.sh

release:
    cargo build -q --release -p scivolo -p scivolo-fetch

# Copy the library jars (Scala Native's, the Scala standard library) from the Coursier cache
# into ref/libs.
libs:
    mkdir -p ref/libs
    for j in $(find ~/Library/Caches/Coursier/v1 ~/.cache/coursier/v1 \
        \( -path '*org/scala-native/*' \( -name '*_native0.5_3-{{ NATIVE }}.jar' \
        -o -name 'scalalib_native0.5_3-{{ SCALA }}%2B{{ NATIVE }}.jar' \) -o -name 'scala-library-{{ SCALA }}.jar' \) \
        ! -name '*-sources.jar' 2>/dev/null); do cp "$j" ref/libs/; done

# Download the library jars (Scala Native's, the Scala standard library) from Maven Central
# into ref/libs.
fetch-libs:
    scripts/fetch-libs.sh

# Let dotc decide the subtype pairs of crates/tasty's fixture (scala-cli).
subtype-oracle:
    scripts/subtype-oracle.py

# Let dotc compute lub, join and glb, base types and member types of crates/tasty's fixture
# types (scala-cli).
type-oracle:
    scripts/type-oracle.py

# Compile the library of inline methods that crates/typer/tests/inlined/libbodies.scala calls.
inline-fixture:
    scala-cli --power package --library --server=false -S {{ SCALA }} crates/typer/tests/inlined/lib/*.scala -o crates/typer/tests/inlined/lib/lib.jar -f

# Compile tests/jvm/javajar/legacy and each directory of tests/jvm/scala2 with Scala 2.13 into the
# jar of Scala 2 class files beside its sources; guard.jar gets the object classes of
# Swapped.scala, whose methods' erasures differ from its pickle's.
scala2-fixture:
    #!/usr/bin/env bash
    set -euo pipefail
    pkg() { scala-cli --power package --library --server=false -S 2.13.16 "$@" -f; }
    pkg tests/jvm/javajar/legacy/Old.scala -o tests/jvm/javajar/legacy/legacy.jar
    for dir in tests/jvm/scala2/*/; do
        name=$(basename "$dir")
        pkg "$dir"Lib.scala -o "$dir$name.jar"
    done
    swap=tmp/scala2-fixture/guard; rm -rf "$swap"; mkdir -p "$swap/classes"
    pkg tests/jvm/scala2/guard/Swapped.scala -o "$swap/swapped.jar"
    unzip -q "$swap/swapped.jar" -d "$swap/classes"
    jar uf tests/jvm/scala2/guard/guard.jar -C "$swap/classes" 'guard/O$.class' 'guard/V$.class'

# Count the classes the Scala 2 pickles of the jars enter and the classes and members they refuse,
# by reason with names left out.
scala2-report +jars:
    #!/usr/bin/env bash
    set -euo pipefail
    cp=(); for j in {{jars}}; do cp+=(--cp "$j"); done
    cargo run -q --release -p scivolo-jvm -- --scala2-report "${cp[@]}" -d tmp/scala2-report \
        | sed -E 's/^(class|member): .*(of a jar|implicit member `[^`]*`): /\1: /; s/`[^`]*`/_/g' \
        | sort | uniq -c | sort -rn

# Compile crates/lower/tests/<name>/lib into its lib.jar (TASTy) and <name>.scala against it
# into Scala Native's NIR beside it.
split-fixture name:
    #!/usr/bin/env bash
    set -euo pipefail
    dir={{ justfile_directory() }}/crates/lower/tests/{{ name }}
    tmp=tmp/split-fixture/{{ name }}
    rm -rf "$tmp" "$dir"/*.nir "$dir/lib/lib.jar"
    sn() { scala-cli --power compile --quiet --native --native-version {{ NATIVE }} --scala {{ SCALA }} --server=false "$@"; }
    sn --workspace "$tmp/ws-lib" -d "$tmp/lib" "$dir"/lib/*.scala
    sn --scalac-option -sourceroot --scalac-option "$dir" --extra-jars "$tmp/lib" \
        --workspace "$tmp/ws" -d "$tmp/out" "$dir/{{ name }}.scala"
    (cd "$tmp/lib" && zip -q -X -r "$dir/lib/lib.jar" . -i '*/' '*.tasty')
    cp "$tmp"/out/*.nir "$dir"

# Compile the macro library tests/macros/lib with Scala Native into tests/macros/lib/macros.jar:
# NIR and TASTy, as a `--dep` jar holds them, and the class files dotty's oracle runs (javac's of
# its Java sources); and into tests/macros/lib/macros-jvm.jar, the same without NIR, as a JVM-only
# library ships; then `legacy-fixture` and `legacy331-fixture`.
macro-fixture: && legacy-fixture legacy331-fixture
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/macro-fixture
    scala-cli --power compile --quiet --native --native-version {{ NATIVE }} --scala {{ SCALA }} --server=false \
        --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} \
        --workspace tmp/macro-fixture/ws -d tmp/macro-fixture/out tests/macros/lib/Macros.scala \
        tests/macros/lib/EmptyPackage.scala tests/macros/lib/Retained.scala \
        tests/macros/lib/Annotated.scala tests/macros/lib/Extending.scala tests/macros/lib/Inlined.scala \
        tests/macros/lib/Unions.scala tests/macros/lib/Overridden.scala tests/macros/lib/Universal.scala \
        tests/macros/lib/PackageObjects.scala tests/macros/lib/Parking.scala tests/macros/lib/Locals.scala \
        tests/macros/lib/*.java
    javac --release 17 -d tmp/macro-fixture/out tests/macros/lib/*.java
    rm -f tests/macros/lib/macros.jar tests/macros/lib/macros-jvm.jar
    (cd tmp/macro-fixture/out && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/macros.jar . -i '*/' '*.nir' '*.tasty' '*.class')
    (cd tmp/macro-fixture/out && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/macros-jvm.jar . -i '*/' '*.tasty' '*.class')

# Compile tests/macros/lib/Scala31.scala with Scala Native and Scala 3.1.3, whose quotes go
# through `unpickleExpr`, into tests/macros/lib/scala31.jar (NIR and TASTy); Scala 3.1 reads only
# JDK 17's class files.
scala31-fixture:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/macro-fixture/ws31 tmp/macro-fixture/out31 tests/macros/lib/scala31.jar
    scala-cli --power compile --quiet --native --native-version {{ NATIVE }} --scala 3.1.3 --jvm 17 \
        --server=false --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} \
        --workspace tmp/macro-fixture/ws31 -d tmp/macro-fixture/out31 tests/macros/lib/Scala31.scala
    (cd tmp/macro-fixture/out31 && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/scala31.jar . -i '*/' '*.nir' '*.tasty')

# Compile tests/macros/lib/Legacy33.scala for the JVM with Scala 3.3.3, whose TASTy has the
# encodings before 3.5 (as play-json 3.0.6's), into tests/macros/lib/legacy33.jar.
legacy-fixture:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/macro-fixture/ws33 tmp/macro-fixture/out33 tests/macros/lib/legacy33.jar
    scala-cli --power compile --quiet --scala 3.3.3 --server=false \
        --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} \
        --workspace tmp/macro-fixture/ws33 -d tmp/macro-fixture/out33 \
        tests/macros/lib/Legacy33.scala tests/macros/lib/legacy/*.scala tests/macros/lib/legacy/*.java
    javac --release 17 -d tmp/macro-fixture/out33 tests/macros/lib/legacy/*.java
    cp tests/macros/lib/legacy/Messages.properties tmp/macro-fixture/out33/legacy/
    (cd tmp/macro-fixture/out33 && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/legacy33.jar . -i '*/' '*.tasty' '*.class' '*.properties')

# Compile tests/macros/lib/Legacy331.scala for the JVM with Scala 3.3.1, whose quote patterns
# list their type variables in another order (as slick 3.6.1's), into
# tests/macros/lib/legacy331.jar.
legacy331-fixture:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/macro-fixture/ws331 tmp/macro-fixture/out331 tests/macros/lib/legacy331.jar
    scala-cli --power compile --quiet --scala 3.3.1 --server=false \
        --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} \
        --workspace tmp/macro-fixture/ws331 -d tmp/macro-fixture/out331 tests/macros/lib/Legacy331.scala
    (cd tmp/macro-fixture/out331 && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/legacy331.jar . -i '*/' '*.tasty' '*.class')

# Compile tests/pickle/Probe.scala with Scala Native against the classes of
# tests/jvm/javajar/shapes (javac, into tests/pickle/shapes.jar): its TASTy into
# tests/pickle/probe.jar, the quote of each method into tests/pickle/probe-<method>.tasty.
pickle-fixture:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/pickle-fixture
    javac --release 17 -d tmp/pickle-fixture/java tests/jvm/javajar/shapes/Box.java
    rm -f tests/pickle/shapes.jar
    (cd tmp/pickle-fixture/java && zip -q -X -r {{ justfile_directory() }}/tests/pickle/shapes.jar .)
    scala-cli --power compile --quiet --native --native-version {{ NATIVE }} --scala {{ SCALA }} --server=false \
        --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} --jar tests/pickle/shapes.jar \
        --workspace tmp/pickle-fixture/ws -d tmp/pickle-fixture/out tests/pickle/Probe.scala
    rm -f tests/pickle/probe.jar tests/pickle/probe-*.tasty
    (cd tmp/pickle-fixture/out && zip -q -X -r {{ justfile_directory() }}/tests/pickle/probe.jar . -i '*/' '*.tasty')
    cargo build -q --release -p scivolo-nir-dump
    target/release/scivolo-nir-dump 'tmp/pickle-fixture/out/probe/Probe$.nir' > tmp/pickle-fixture/probe.dump
    python3 -I tests/pickle/quotes.py tmp/pickle-fixture/probe.dump tests/pickle

# Rebuild the checked-in libs/javalib-tasty-NATIVE.jar with `lib-jar javalib`, the TASTy we
# pickle from javalib's sources.
javalib-tasty: (lib-jar "javalib")
    cp tmp/lib/javalib/javalib-tasty-{{ NATIVE }}.jar libs/

# Build Scala Native's javalib TASTy (sbt, JDK) from ref/scala-native into the checked-in jar.
javalib-tasty-sbt:
    scripts/javalib-tasty.sh

# Rebuild the checked-in libs/jdk-stubs.jar, the TASTy of libs/jdk-stubs as scivolo-jvm writes
# it (a JDK 21) but that of JdkMemberDeclarations.scala and JdkConstants.scala, and
# libs/jdk-declarations.jar, that of JdkDeclarations.scala, JdkMemberDeclarations.scala and
# JdkConstants.scala under jdk-declarations/ and that of JdkClasses.scala and JdkClassConstants.scala.
jdk-stubs:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -q --release -p scivolo-jvm
    rm -rf tmp/jdk-stubs/out tmp/jdk-stubs/decl
    target/release/scivolo-jvm --tasty-only -d tmp/jdk-stubs/out libs/jdk-stubs/*.scala
    find tmp/jdk-stubs/out -name '*.tasty' -exec touch -t 201001010000 {} +
    rm -f libs/jdk-stubs.jar
    (cd tmp/jdk-stubs/out && grep -rLE --include='*.tasty' 'Jdk(MemberDeclarations|Constants).scala' . | sed 's|^\./||' | sort \
        | zip -q -X {{ justfile_directory() }}/libs/jdk-stubs.jar -@)
    mkdir -p tmp/jdk-stubs/decl/jdk-declarations
    (cd tmp/jdk-stubs/out && grep -rlE --include='*.tasty' 'Jdk((Member)?Declarations|Constants).scala' . | cpio -pdm ../decl/jdk-declarations 2> /dev/null)
    (cd tmp/jdk-stubs/out && grep -rlE --include='*.tasty' 'JdkClass(es|Constants).scala' . | cpio -pdm ../decl 2> /dev/null)
    rm -f libs/jdk-declarations.jar
    (cd tmp/jdk-stubs/decl && find . -name '*.tasty' | sed 's|^\./||' | sort | zip -q -X {{ justfile_directory() }}/libs/jdk-declarations.jar -@)

# Compare the TASTy of jdk-stubs with that dotty's pickler writes (scala-cli) by meaning (ADR 0153),
# then list the files that are not byte-equal; fails on a difference in meaning.
jdk-stubs-check: jdk-stubs
    rm -rf tmp/jdk-stubs/ref
    mkdir -p tmp/jdk-stubs/ref
    scala-cli --power compile --quiet --scala {{ SCALA }} --server=false --workspace tmp/jdk-stubs/ws \
        -d tmp/jdk-stubs/classes libs/jdk-stubs \
        -O -Yearly-tasty-output -O {{ justfile_directory() }}/tmp/jdk-stubs/ref -O -Ystop-before:erasure \
        -O -sourceroot -O {{ justfile_directory() }}
    python3 scripts/jvm-tasty.py tmp/jdk-stubs/ref tmp/jdk-stubs/out
    diff -rq tmp/jdk-stubs/ref tmp/jdk-stubs/out || true

# Check out Scala Native's tagged sources into ref/scala-native.
fetch-scala-native:
    scripts/fetch-scala-native.sh

# Build the relocatable distribution tmp/dist/scivolo-<version>-<target>/ (bin/, lib/) and its
# .tar.gz.
dist:
    python3 scripts/dist.py build

# Check that the Rust crates in the distributed programs have allowed licences and their texts.
licences-check:
    python3 scripts/dist.py licences

# Run hello.scala through each program of a copy of the distribution, without the workspace's
# jars or caches, 30 s per step.
dist-check:
    python3 scripts/dist.py check

# sbt's global base for building the sbt plugin: without the user's global sbt settings and
# plugins (tmp/sbt-global instead of ~/.sbt/1.0).
sbt_plugin_global := justfile_directory() / "tmp/sbt-global"

# Run the sbt plugin's scripted tests (sbt-plugin/plugin/src/sbt-test) with the distribution: all in
# sbt 1, those of the group `sbt-scivolo` in sbt 2.
sbt-plugin-test: dist
    cd sbt-plugin && SCIVOLO_HOME="$(python3 ../scripts/dist.py path)" sbt -batch -Dsbt.global.base={{ sbt_plugin_global }} plugin/scripted "++ 3.x" "plugin/scripted sbt-scivolo/*"

# Publish the sbt 1 and sbt 2 plugins and their compiler bridge to the local Ivy repository, as the
# workspace version, with `-SNAPSHOT` outside its release tag.
sbt-plugin-publish-local:
    cd sbt-plugin && sbt -batch -Dsbt.global.base={{ sbt_plugin_global }} +publishLocal

# Run sbt with the commands `args` in the sbt project `dir`, the distribution as SCIVOLO_HOME;
# Firefox, which browser tests start, runs headless; sbt 2 runs in the foreground, without its client.
[positional-arguments]
sbt-try dir *args:
    home="$(python3 scripts/dist.py path)" && cd "$1" && shift && MOZ_HEADLESS=true SCIVOLO_HOME="$home" sbt -batch --server "$@"

# Whether `ci` runs the release `check`: SCIVOLO_RELEASE_CHECK, `true` when unset.
release_check := env_var_or_default("SCIVOLO_RELEASE_CHECK", "true")

# Everything a pipeline job runs; the cache it leaves holds only the entries it used. The
# browser's module is linted, built and tested on Linux only, `check` only when `release_check`.
ci: target-trim cache-mark fetch-libs fetch-scala-js-ld native-stale gates test-portable script-test licences-check style
    if [ "{{ os() }}" = linux ]; then "{{ just_executable() }}" web-lint web-test; fi
    if [ "{{ release_check }}" = true ]; then "{{ just_executable() }}" check; fi
    "{{ just_executable() }}" cache-prune

# The size of target/ in KiB above which `target-trim` removes it in CI.
target_limit_kib := "20000000"

# In CI, run `cargo clean` when target/ is larger than `target_limit_kib`.
target-trim:
    if [ -n "${CI:-}" ] && [ -d target ] && [ "$(du -sk target | cut -f1)" -gt {{ target_limit_kib }} ]; then \
        cargo clean; \
    fi

# Mark the time from which `cache-prune` counts cache entries as used.
cache-mark:
    mkdir -p tmp
    touch tmp/cache-mark

# Remove the library images, snapshots, compiled scripts and AOT units not used since `cache-mark`.
cache-prune:
    find tmp/cache -mindepth 1 -maxdepth 2 ! -newer tmp/cache-mark \( -path 'tmp/cache/libs-*' \
        -o -path 'tmp/cache/snap-*' -o -path 'tmp/cache/scripts/*' -o -path 'tmp/cache/aot-units/*' \) \
        -prune -exec rm -rf {} +

# Scala Native's whole unit-test suite, as the pipeline's suite job runs it.
ci-suite: fetch-libs fetch-scala-native (sn-build "all") (sn-report "1800")

# The library checks of the scheduled pipeline, all run, then failing if one failed: `lib-oracle`
# unless tmp/lib/sn is complete, `lib-compile all` against the baselines of tests/lib,
# `lib-jar-report` against `ci-suite`'s report and, beside `ci-suite` and the report at a lower
# priority, `lib-link` of the published jars (with commit `since`, of the programs changed since),
# then ours.
ci-lib since="": fetch-libs fetch-scala-native
    #!/usr/bin/env bash
    set -uo pipefail
    test -f tmp/lib/sn/.complete || just lib-oracle || exit 1
    failed=()
    for m in {{ LIB_MODULES }}; do mkdir -p tmp/lib/$m && cp tests/lib/$m.tsv tmp/lib/$m/baseline.tsv; done
    just lib-compile all || failed+=(lib-compile)
    just lib-jars || failed+=(lib-jars)
    just lib-jar windowslib || failed+=(lib-jar)
    mkdir -p tmp/lib-link && rm -f tmp/lib-link/failed
    (nice -n 10 just lib-link published '' '{{ since }}' || echo "lib-link published" >> tmp/lib-link/failed
        nice -n 10 just lib-link ours || echo "lib-link ours" >> tmp/lib-link/failed) > tmp/lib-link/ci.log 2>&1 &
    just ci-suite || failed+=(ci-suite)
    just lib-jars-report || failed+=(lib-jar-report)
    python3 scripts/sn-report-compare.py tmp/sn-report tmp/sn-report-ours || failed+=(sn-report-compare)
    wait
    cat tmp/lib-link/ci.log
    while read -r f; do failed+=("$f"); done < <(cat tmp/lib-link/failed 2>/dev/null)
    [ ${#failed[@]} -eq 0 ] || { echo "failed: ${failed[*]}" >&2; exit 1; }

# Run the Python scripts' unit tests (scripts/*_test.py).
script-test:
    python3 -m unittest discover -s scripts -p '*_test.py'

# The three gates that must pass before every commit.
gates: fmt-check lint test

# Apply formatting.
fmt:
    cargo fmt --all

# Check formatting without writing.
fmt-check:
    cargo fmt --all -- --check

# Lint every target, warnings denied.
lint *args:
    cargo clippy --workspace --all-targets {{ locked }} {{ args }} -- -D warnings

# Lint with the minimum Rust release (`rust-version`).
lint-msrv:
    rustup run 1.97.0 cargo clippy --workspace --all-targets -- -D warnings

# Run the whole test suite: by cargo-nextest when installed (test binaries in parallel, then the
# doctests), else by `cargo test`.
test *args:
    if cargo nextest --version >/dev/null 2>&1; then \
        cargo nextest run --workspace --no-tests=pass {{ locked }} {{ args }} && \
        cargo test --workspace --doc {{ locked }}; \
    else \
        cargo test --workspace {{ locked }} {{ args }}; \
    fi

# Lint the VM's portable mode (ADR 0127) and run its heap's tests, the REPL transcripts and its
# own tests in it.
test-portable:
    cargo clippy -p scivolo-repl --features portable --all-targets {{ locked }} -- -D warnings
    cargo test -p scivolo-vm --features portable {{ locked }} --lib heap::portable
    if cargo nextest --version >/dev/null 2>&1; then \
        cargo nextest run -p scivolo-repl --features portable {{ locked }} --test scripted --test portable --test portable_stress; \
    else \
        cargo test -p scivolo-repl --features portable {{ locked }} --test scripted --test portable --test portable_stress; \
    fi

# Lint the browser's module in portable mode.
web-lint:
    cargo clippy -p scivolo-web --features portable --all-targets {{ locked }} -- -D warnings

# The browser's module, built by a rustup toolchain, which has the wasm32 target.
web_wasm := "target/wasm32-unknown-unknown/web/web.wasm"

# Build the browser's module (crates/web) into `web_wasm`, with rustup's toolchain of the
# `rustc` version on the PATH, installed with the wasm32 target if missing.
web-build:
    #!/usr/bin/env bash
    set -euo pipefail
    tc="$(rustc --version | cut -d' ' -f2)"
    rustup toolchain install "$tc" --profile minimal --target wasm32-unknown-unknown >/dev/null
    RUSTC="$(rustup which --toolchain "$tc" rustc)" "$(rustup which --toolchain "$tc" cargo)" \
        build -p scivolo-web --lib --profile web --target wasm32-unknown-unknown {{ locked }}

# Run the REPL transcripts, the time limit and the refusals in the browser's module under node.
web-test: web-build
    node web/test.mjs {{ web_wasm }} "$(cargo run -q -p scivolo-web --bin scivolo-web-image {{ locked }})" tests/repl

# Build the browser REPL into `dir`: `index.html` and a directory named by the hash of the other
# files (module, gzipped library image, scripts, style), which `index.html` loads.
# `python3 -m http.server -d tmp/web-dist 8000` serves it at http://localhost:8000.
web-dist dir="tmp/web-dist": web-build
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf {{ dir }}
    mkdir -p {{ dir }}/build
    gzip -9 -n -c "$(cargo run -q -p scivolo-web --bin scivolo-web-image {{ locked }})" > {{ dir }}/build/libs.img.gz
    cp web/style.css web/*.js {{ dir }}/build/
    cp {{ web_wasm }} {{ dir }}/build/scivolo.wasm
    hash="$(cat {{ dir }}/build/* | shasum -a 256 | cut -c1-12)"
    mv {{ dir }}/build {{ dir }}/"$hash"
    sed "s|@BUILD@|$hash|g" web/index.html > {{ dir }}/index.html

# Open a merge request of the current branch into `target`, described by tmp/mr.md.
mr-create title target="main" *flags:
    glab mr create --source-branch "$(git branch --show-current)" --target-branch '{{ target }}' --title '{{ title }}' --description "$(cat tmp/mr.md)" {{ flags }}

# Open a merge request of branch `source` into main, described by tmp/mr.md.
mr-create-from source title *flags:
    glab mr create --source-branch '{{ source }}' --target-branch main --title '{{ title }}' --description "$(cat tmp/mr.md)" {{ flags }}

# Create an issue with comma-separated `labels`, described by tmp/issue.md.
issue-create title labels:
    glab issue create --title '{{ title }}' --label '{{ labels }}' --description "$(cat tmp/issue.md)"

# Replace the description of issue `id` with the text in tmp/issue.md.
issue-update id:
    glab issue update {{ id }} --description "$(cat tmp/issue.md)"

# Comment on issue `id` with the text in tmp/issue.md.
issue-note id:
    glab issue note {{ id }} --message "$(cat tmp/issue.md)"
