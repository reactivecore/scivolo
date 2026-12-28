# Build, lint and test commands. `just --list` shows them by group.

set dotenv-load
set dotenv-filename := "versions.env"

# The Scala version of dotty, the libraries and the oracles (versions.env).
SCALA := env("UPSTREAM_SCALA")

# CI must not update the lockfile; a developer shell may.
locked := if env_var_or_default("CI", "") == "" { "" } else { "--locked" }

# Scala Native's library jars, fetched by `just fetch-libs`.
export SCIVOLO_LIBS := justfile_directory() + "/ref/libs"

# The library image of development runs.
export SCIVOLO_CACHE := justfile_directory() + "/tmp/cache"

# The modules of Scala Native's library with a jar of their own, windowslib left out.
NATIVE_JARS := "nativelib clib posixlib javalib auxlib scalalib test-interface-sbt-defs test-interface junit-runtime"

# The modules of `lib-compile all`.
LIB_MODULES := "nativelib clib posixlib windowslib javalib auxlib scalalib test-interface-sbt-defs test-interface-common test-interface junit-runtime"

# The Scala Native version whose library, plugin and toolchain the recipes use (versions.env).
NATIVE := env("UPSTREAM_SCALA_NATIVE")

# Runs a command for at most 20 s; fails when there is no such command.
limited := "perl -e 'alarm 20; exec @ARGV or die \"@ARGV: $!\\n\"'"

# Compiles with Scala Native, as its NIR in the repository is compiled.
sn_compile := "scala-cli --power compile --quiet --native --native-version " + NATIVE + " --scala " + SCALA + " --server=false"

# Runs an oracle, a Scala program of scripts/, in the workspace directory that follows.
oracle := "scala-cli --power run --server=false --quiet --workspace"

# Prints, compares or checks Scala.js IR files.
sjsir := oracle + " tmp/js/ws scripts/sjsir.scala --"

[group('gates')]
default: gates

# Compile Scala Native's shared unit tests (default: the language tests in `scala`) and run
# them in the VM. Needs `ref/scala-native` (`just fetch-scala-native`) and scala-cli.
[group('native tests'), doc("Compile Scala Native's shared unit tests and run them in the VM")]
sn-tests *dirs:
    scripts/sn-tests.sh {{ dirs }}
    cargo build -q --release -p scivolo -p scivolo-fetch
    scripts/sn-run.sh

# Run test program `name` from tests/programs in the release VM, stopped after `SCIVOLO_TIMEOUT`
# seconds (default 60).
[group('run'), doc("Run test program `name` in the release VM")]
run name *args: release
    SCIVOLO_TIMEOUT=${SCIVOLO_TIMEOUT:-60} target/release/scivolo --cp tests/programs/{{ name }} {{ name }} {{ args }}

# Run a `.scala` or `.sc` file (relative to the current directory), compiled unless cached.
[group('run')]
[no-cd]
script file *args: release
    {{ justfile_directory() }}/target/release/scivolo {{ file }} {{ args }}

# Build method `entry` (an `(Int) => Int`) of test program `name` as the native executable
# tmp/aot/<name>, which prints the method's result for its first argument.
[group('aot'), doc("Build method `entry` of a test program as a native executable")]
aot-build name entry: (_build "aot fetch")
    {{ limited }} target/release/scivolo-aot --cp tests/programs/{{ name }} --entry {{ entry }} -o tmp/aot/{{ name }}

# Link the executable tmp/aot/timed/<out> with scivolo-aot's arguments `args` (sources, `--cp`,
# `--dep`, `--main` …) and print the wall time of each phase; stopped after 60 s.
[group('aot'), doc("Link an executable with scivolo-aot and print the wall time of its phases")]
aot-timings out *args: (_build "aot fetch")
    mkdir -p {{ parent_directory("tmp/aot/timed/" + out) }}
    perl -e 'alarm 60; exec @ARGV' target/release/scivolo-aot --timings -o tmp/aot/timed/{{ out }} {{ args }}

# Build test program `name` (main class `name`) as the native executable tmp/aot/<name>, with the
# options `flags` (e.g. `--no-multithreading`), and compare its output with its `.check` file; compile
# and run stop after 20 s each.
[group('aot'), doc("Build a test program as a native executable and check its output")]
aot-check name *flags: (_build "aot fetch")
    #!/usr/bin/env bash
    set -euo pipefail
    {{ limited }} target/release/scivolo-aot {{ flags }} --cp tests/programs/{{ name }} -o tmp/aot/{{ name }} {{ name }}
    {{ limited }} tmp/aot/{{ name }} > tmp/aot/{{ name }}.out
    diff tmp/aot/{{ name }}.out tests/programs/{{ name }}/{{ name }}.check
    echo "{{ name }}: ok"

# Build every test program as a native executable, with the options `flags` (e.g.
# `--no-multithreading`), and compare each output with its `.check` file, compile and run stopped
# after 20 s each; failures with the first line of their error, or `timeout (compile)` /
# `timeout (run)`, go to tmp/aot/failures.txt.
[group('aot'), doc("aot-check of every test program, failures in tmp/aot/failures.txt")]
aot-check-all *flags: (_build "aot fetch")
    #!/usr/bin/env bash
    mkdir -p tmp/aot
    : > tmp/aot/failures.txt
    pass=0; fail=0
    failed() { fail=$((fail + 1)); echo "$1: $2" >> tmp/aot/failures.txt; }
    for dir in tests/programs/*/; do
      name=$(basename "$dir")
      [ -f "$dir$name.check" ] || continue
      {{ limited }} target/release/scivolo-aot {{ flags }} --cp "$dir" -o "tmp/aot/$name" "$name" 2> "tmp/aot/$name.err"
      status=$?
      if [ $status -eq 142 ]; then failed "$name" "timeout (compile)"; continue; fi
      if [ $status -ne 0 ]; then failed "$name" "$(head -c 300 "tmp/aot/$name.err" | head -n 1)"; continue; fi
      {{ limited }} "tmp/aot/$name" > "tmp/aot/$name.out" 2>> "tmp/aot/$name.err"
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
[group('aot'), doc("Build the Scala files of `dir` as a native executable and run it")]
aot-src dir main *args: (_build "aot fetch")
    mkdir -p tmp/aot/src
    {{ limited }} target/release/scivolo-aot -o tmp/aot/src/{{ main }} --main {{ main }} {{ dir }}
    {{ limited }} tmp/aot/src/{{ main }} {{ args }}

# Build the sources of tests/aot/<name> as a native executable with the options `flags` and run it
# `runs` times with a heap of `heap` bytes (e.g. `4M`), each run against its `.check` file and
# stopped after 20 s; prints the failed runs and their count, the time taken, the slowest run and
# the last run's stderr.
[group('aot'), doc("Run a program of tests/aot many times against its `.check`")]
aot-repeat name runs heap *flags: (_build "aot fetch")
    #!/usr/bin/env bash
    mkdir -p tmp/aot/repeat
    bin=tmp/aot/repeat/{{ name }}
    {{ limited }} target/release/scivolo-aot {{ flags }} -o "$bin" --main {{ name }} tests/aot/{{ name }} || exit 1
    export GC_INITIAL_HEAP_SIZE={{ heap }} GC_MAXIMUM_HEAP_SIZE={{ heap }}
    failed=0; slowest=0; start=$SECONDS
    for i in $(seq {{ runs }}); do
      began=$SECONDS
      {{ limited }} "$bin" > "$bin.out" 2> "$bin.err"
      status=$?
      took=$((SECONDS - began)); [ $took -gt $slowest ] && slowest=$took
      if [ $status -ne 0 ] || ! diff -q "$bin.out" tests/aot/{{ name }}/{{ name }}.check > /dev/null; then
        failed=$((failed + 1))
        echo "run $i: exit $status"
        cp "$bin.out" "$bin.$i.out"; cp "$bin.err" "$bin.$i.err"
      fi
    done
    head -n 3 "$bin.err"
    echo "{{ name }}: $failed of {{ runs }} runs failed; $((SECONDS - start)) s, slowest run $slowest s"

# Like `aot-repeat`, with `jobs` loops of `runs` runs each in parallel, for failures that need
# load; prints the failures counted by exit status and the last line of stderr. The failed runs'
# output goes to tmp/aot/stress/<name>.<job>.<run>.{out,err}.
[group('aot'), doc("Run a program of tests/aot many times in parallel loops against its `.check`")]
aot-stress name runs heap jobs *flags: (_build "aot fetch")
    #!/usr/bin/env bash
    mkdir -p tmp/aot/stress
    bin=tmp/aot/stress/{{ name }}
    rm -f "$bin".*
    {{ limited }} target/release/scivolo-aot {{ flags }} -o "$bin" --main {{ name }} tests/aot/{{ name }} || exit 1
    export GC_INITIAL_HEAP_SIZE={{ heap }} GC_MAXIMUM_HEAP_SIZE={{ heap }}
    start=$SECONDS
    loop() {
      for i in $(seq {{ runs }}); do
        {{ limited }} "$bin" > "$bin.$1.out" 2> "$bin.$1.err"
        status=$?
        if [ $status -ne 0 ] || ! diff -q "$bin.$1.out" tests/aot/{{ name }}/{{ name }}.check > /dev/null; then
          echo "exit $status: $(grep -v '^\[probe\]' "$bin.$1.err" | head -n 1 | cut -c 1-120)" >> "$bin.$1.failures"
          cp "$bin.$1.out" "$bin.$1.$i.out"; cp "$bin.$1.err" "$bin.$1.$i.err"
        fi
      done
      touch "$bin.$1.failures"
    }
    for j in $(seq {{ jobs }}); do loop "$j" & done
    wait
    cat "$bin".*.failures | sed 's/^\(exit [0-9]*: \)\[[^]]*\] \[[^]]*\] /\1/' | sort | uniq -c | sort -rn
    echo "{{ name }}: $(cat "$bin".*.failures | wc -l | tr -d ' ') of $(({{ runs }} * {{ jobs }})) runs failed; $((SECONDS - start)) s"

# Waits up to `limit` seconds for a process whose executable is named `name` to run longer than
# `secs` seconds, then samples its thread stacks as `proc-stacks` does.
[group('aot'), doc("Wait for a process of an executable name that hangs and sample its stacks")]
proc-hang name secs limit:
    #!/usr/bin/env bash
    mkdir -p tmp/stacks
    for _ in $(seq {{ limit }}); do
      for pid in $(pgrep -x {{ quote(name) }}); do
        t=$(ps -o etime= -p "$pid" | tr -d ' :')
        if [ -n "$t" ] && [ "$((10#$t))" -ge {{ secs }} ]; then
          sample "$pid" 1 -file "tmp/stacks/{{ name }}.$pid.txt" > /dev/null 2>&1
          echo "tmp/stacks/{{ name }}.$pid.txt"
          exit 0
        fi
      done
      sleep 1
    done
    echo "none"

# List the processes whose executable is named `name`: elapsed and CPU time, state, and pending
# and blocked signals.
[group('aot'), doc("List the processes of an executable name with their elapsed time and signals")]
procs name:
    #!/usr/bin/env bash
    pids=$(pgrep -x {{ quote(name) }} | paste -sd, -)
    if [ -z "$pids" ]; then echo "none"; exit 0; fi
    ps -o pid,etime,time,stat,pending,blocked,command -p "$pids" || true

# Print the call graph of every thread of the processes whose executable is named `name`
# (macOS `sample`, one second each) into tmp/stacks/<name>.<pid>.txt and print each path.
[group('aot'), doc("Sample the thread stacks of the processes of an executable name")]
proc-stacks name:
    #!/usr/bin/env bash
    mkdir -p tmp/stacks
    for pid in $(pgrep -x {{ quote(name) }}); do
      ps -o pid,etime,stat,command -p "$pid"
      sample "$pid" 1 -file "tmp/stacks/{{ name }}.$pid.txt" > /dev/null 2>&1
      echo "tmp/stacks/{{ name }}.$pid.txt"
    done

# Build the sources of tests/aot/<name> with Scala Native into tmp/aot/native/<name> and run it with
# `args` and a heap of `heap` bytes, to compare its output with ours.
[group('aot'), doc("Build a program of tests/aot with Scala Native and run it")]
aot-native name heap *args:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p tmp/aot/native/work
    scala-cli --power package --quiet -S {{ SCALA }} --native --native-version {{ NATIVE }} --server=false \
      --workspace tmp/aot/native/work -f -o tmp/aot/native/{{ name }} tests/aot/{{ name }}
    export GC_INITIAL_HEAP_SIZE={{ heap }} GC_MAXIMUM_HEAP_SIZE={{ heap }}
    {{ limited }} tmp/aot/native/{{ name }} {{ args }}

# Build the sources of tests/aot/<name> with Scala Native like `aot-native` and run it `runs` times
# with a heap of `heap` bytes, each run against its `.check` file; prints the failed runs and their
# count.
[group('aot'), doc("Run a program of tests/aot built with Scala Native many times")]
aot-native-repeat name runs heap:
    #!/usr/bin/env bash
    mkdir -p tmp/aot/native/work
    bin=tmp/aot/native/{{ name }}
    scala-cli --power package --quiet -S {{ SCALA }} --native --native-version {{ NATIVE }} --server=false \
      --workspace tmp/aot/native/work -f -o "$bin" tests/aot/{{ name }} || exit 1
    export GC_INITIAL_HEAP_SIZE={{ heap }} GC_MAXIMUM_HEAP_SIZE={{ heap }}
    failed=0
    for i in $(seq {{ runs }}); do
      {{ limited }} "$bin" > "$bin.out" 2> "$bin.err"
      status=$?
      if [ $status -ne 0 ] || ! diff -q "$bin.out" tests/aot/{{ name }}/{{ name }}.check > /dev/null; then
        failed=$((failed + 1))
        echo "run $i: exit $status: $(head -n 1 "$bin.err")"
      fi
    done
    head -n 3 "$bin.err"
    echo "{{ name }} (Scala Native): $failed of {{ runs }} runs failed"

# Build every test program from its `.scala` sources as a native executable in build mode `mode` and
# compare each output with its `.check` file, stopping what hangs; rows go to
# tmp/aot/src/results.tsv, the failures grouped by reason to tmp/aot/src/refusals.txt, those of
# another mode than debug to tmp/aot/src-<mode>.
[group('aot'), doc("Every test program from source as a native executable, against its `.check`")]
aot-src-all mode="debug": fetch-libs (_build "aot fetch")
    python3 scripts/aot_src.py {{ mode }}

# Compile Scala Native's tests of virtual threads and continuations (test classes whose names
# contain `filter`) with Scala Native into NIR, link them as one native executable and run each
# test class by itself, stopped after 25 s; rows go to tmp/aot/sn/results.tsv.
[group('aot'), doc("Scala Native's virtual thread and continuation tests as a native executable")]
aot-sn-tests filter="": fetch-libs fetch-scala-native (_build "aot fetch")
    python3 scripts/aot_sn_tests.py {{ quote(filter) }}

# Build the MUnit suite `suite` (a class name in full) from the `.scala` files and directories
# `sources` with MUnit 1.3.6 as the native executable tmp/aot/munit/<suite> and run it through
# MUnit's test framework; compile and run stop after 60 s and 25 s.
[group('aot'), doc("Build an MUnit suite from source as a native executable and run it")]
[positional-arguments]
aot-munit suite +sources: fetch-libs (_build "aot fetch")
    #!/usr/bin/env bash
    set -euo pipefail
    suite="$1" && shift
    mkdir -p tmp/aot/munit
    perl -e 'alarm 60; exec @ARGV' target/release/scivolo-aot --dep org.scalameta::munit::1.3.6 \
      -o "tmp/aot/munit/$suite" --main munitrunner tests/munit "$@"
    perl -e 'alarm 25; exec @ARGV' "tmp/aot/munit/$suite" "$suite"

# Build the programs of tests/aot-bench as native executables, with the options `flags` (e.g.
# `--no-multithreading`), into tmp/aot-bench/<label>, for `aot-bench`.
[group('bench'), doc("Build the programs of tests/aot-bench into tmp/aot-bench/<label>")]
aot-bench-build label *flags: (_build "aot fetch")
    python3 scripts/aot_bench.py build {{ label }} {{ flags }}

# Build the programs of tests/aot-bench with Scala Native in `mode` into tmp/aot-bench/<label>, for
# `aot-bench`.
[group('bench'), doc("Build the programs of tests/aot-bench with Scala Native into tmp/aot-bench/<label>")]
aot-bench-native label mode="release-full":
    python3 scripts/aot_bench.py native {{ label }} {{ mode }}

# Wall and CPU time, peak memory and size of the executables `aot-bench-build` and
# `aot-bench-native` built for each of `labels`, in alternating runs.
[group('bench')]
aot-bench runs +labels:
    python3 scripts/aot_bench.py time {{ runs }} {{ labels }}

# The modes of scivolo-aot against Scala Native's release-full on tests/aot-bench (CI: aot-bench:linux).
[group('bench')]
ci-aot-bench runs="7": fetch-libs (aot-bench-native "sn-full") (aot-bench-build "debug") (aot-bench-build "fast" "--mode release-fast") (aot-bench-build "full" "--mode release-full")
    python3 scripts/aot_bench.py time {{ runs }} sn-full full fast debug

# Run the executable `name` that `aot-bench-build` built for `label`, `runs` times.
[group('bench')]
aot-bench-run label name runs="1":
    #!/usr/bin/env bash
    for i in $(seq {{ runs }}); do {{ limited }} tmp/aot-bench/{{ label }}/{{ name }} > /dev/null; done

# Disassemble the functions of executable `exe` whose symbol matches regular expression `symbol`
# into tmp/disasm/<symbol>.s (macOS).
[group('bench'), doc("Disassemble the functions of an executable whose symbol matches a regex")]
aot-disasm exe symbol:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p tmp/disasm
    out="tmp/disasm/$(echo '{{ symbol }}' | tr -c 'A-Za-z0-9_\n' _).s"
    syms=$(nm -j {{ quote(exe) }} | { grep -E {{ quote(symbol) }} || true; } | sed -n '1,50p' | paste -sd, -)
    if [ -z "$syms" ]; then echo "no symbol of {{ exe }} matches {{ symbol }}" >&2; exit 1; fi
    objdump --no-show-raw-insn --disassemble-symbols="$syms" {{ quote(exe) }} > "$out"
    echo "$out"

# The size of each section of executable `exe`, and its largest symbols by the distance to the next
# (macOS).
[group('bench'), doc("Section sizes and largest symbols of an executable")]
aot-sizes exe:
    #!/usr/bin/env bash
    set -eu
    size -m {{ quote(exe) }} | grep -E 'Section|Segment' | grep -v ': 0'
    nm -n --defined-only {{ quote(exe) }} | perl -lane '$a = hex($F[0]); print $a - $pa, " $p" if defined $p; ($p, $pa) = ($F[2], $a)' | sort -rn | head -n 25

# Start the REPL in the release build; `--dep COORDINATE` adds a library fetched by scivolo-fetch.
[group('run')]
[no-cd]
repl *args: release
    {{ justfile_directory() }}/target/release/scivolo {{ args }}

# Compare test programs (default: all) with their `.check` files, with wall time.
[group('run')]
check *names: release
    python3 scripts/program_runs.py check {{ names }}

# Compile test program `name` with Scala Native into its committed NIR and `.check`.
[group('run')]
program-update name:
    python3 scripts/programs.py update {{ name }}

# List test programs (default: all) whose committed NIR or `.check` differs from a rebuild.
[group('run')]
programs-stale *names: (_build "nir-dump")
    python3 scripts/programs.py stale {{ names }}

# The same for the test programs changed since commit `ref` (all if their build changed).
[group('run')]
programs-stale-since ref: (_build "nir-dump")
    python3 scripts/programs.py stale-since '{{ ref }}'

# Print NIR file, directory or jar `path` as text; `?` may stand for `$` (a glob).
[group('nir')]
nir-dump path *args: (_build "nir-dump")
    target/release/scivolo-nir-dump {{ args }} {{ path }}

# Diff the NIR of class `class` (`?` standing for `$`) of Scala file `file` as Scala Native and
# the lowering compile it, definitions sorted, with positions; Scala Native's from the test
# program of that name, else compiled with Scala 3.9.0 into tmp/sn/3.9.0/ when older than `file`.
# The var slots of methods with more than four are matched by name (`var-order`, nir_compare.py).
[group('nir'), doc("Diff the NIR of a class as Scala Native and the lowering compile it")]
nir-cmp file class: (_build "nir-dump lower")
    #!/usr/bin/env bash
    set -euo pipefail
    base=$(basename '{{ file }}' .scala)
    sn="tests/programs/$base"
    if [ ! -d "$sn" ]; then
        sn="tmp/sn/{{ SCALA }}/$base"
        if [ ! -d "$sn" ] || [ '{{ file }}' -nt "$sn" ]; then
            rm -rf "$sn"
            {{ sn_compile }} -d "$sn" '{{ file }}' > /dev/null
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
[group('source'), doc("Search files for an extended regular expression")]
[positional-arguments]
grep pattern *paths='.':
    @grep -rnE --exclude-dir=target --exclude-dir=.git -e "$@"

# List the files under `dir` (default: the repository but target/ and .git/) whose name matches
# glob `name`; `?` may stand for `$`.
[group('source'), doc("List the files whose name matches a glob")]
files name dir='.':
    find {{ quote(dir) }} \( -name target -o -name .git \) -prune -o -name {{ quote(name) }} -print

# Compare the files `scivolo-fetch ARGS` lists with those of `coursier fetch ARGS`, by their path
# in the repository; `file://.` in ARGS stands for crates/fetch/tests/repo.
[group('references'), doc("Compare the files scivolo-fetch lists with coursier's")]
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
[group('run')]
overlay: (_build "nir-dump")
    python3 scripts/overlay.py build

# Whether the committed overlay NIR differs from a rebuild.
[group('run')]
overlay-stale: (_build "nir-dump")
    python3 scripts/overlay.py stale

# Compile Scala Native's unit tests (`all`, or directories) and tests/junit into NIR.
[group('native tests')]
sn-build *dirs:
    scripts/sn-tests.sh {{ dirs }}

# Wall time of test program `name` over `runs` runs, after one warm-up run.
[group('bench')]
bench name runs="10" *args: release
    python3 scripts/bench.py {{ name }} {{ runs }} {{ args }}

# Like bench, alternating runs between the scivolo binary `base` and the release VM.
[group('bench')]
bench-base base name runs="10" *args: release
    python3 scripts/bench.py --base {{ base }} {{ name }} {{ runs }} {{ args }}

# Edit-then-run time of Scala script `file`, cache miss and hit.
[group('bench')]
bench-edit file runs="10": release
    python3 scripts/bench_edit.py {{ file }} {{ runs }}

# Time scivolo-jvm, scivolo-lower and scalac 3.9.0 (cold, and warm in one JVM) compiling all files
# of `codebase` (tasty-core, upickle-core, scalalib, javalib, compiler, compiler-accepted,
# compiler-half or all) as one unit, `runs` times each; tables under tmp/bench-compile. javalib needs
# `just lib-oracle`; compiler-accepted and compiler-half a compiler run first.
[group('bench'), doc("Time scivolo-jvm, scivolo-lower and scalac compiling a codebase")]
bench-compile codebase="all" runs="3": fetch-libs fetch-scala-native (_build "jvm lower")
    python3 scripts/bench_compile.py '{{ codebase }}' '{{ runs }}'

# Compare the CPU instructions the scivolo-jvm of the archive `just dist` made needs for three small
# inputs with tests/instructions.tsv (scripts/instructions.py), as `instructions:linux` does; needs valgrind.
[group('bench'), doc("Compare the compiler's CPU instructions with the recorded ones")]
[linux]
instructions: fetch-libs
    tar -xzf "$(python3 scripts/dist.py path).tar.gz" -C tmp/dist
    python3 scripts/instructions.py

# Compile each program of tests/jvm with scivolo-jvm and of tests/js with scivolo-js on 1, 2 and 8
# threads and require the same exit status, stderr and output bytes (ADR 0147); a program of several
# Scala files also with `--processes` 2 and one per file, but for what depends on the partition (ADR
# 0158, scripts/par_check.py); `compiler` also Scala 3's compiler as bench-compile compiles it. Work
# files under tmp/par-check.
[group('jvm'), doc("Require the same output for any thread and process count")]
par-check *args: fetch-libs (_build "jvm js")
    python3 scripts/par_check.py {{ args }}

# Run test program `name` with call and instruction counts on stderr (`SCIVOLO_PROFILE`).
[group('run')]
vm-profile name *args: release
    SCIVOLO_PROFILE=1 target/release/scivolo --cp tests/programs/{{ name }} {{ name }} {{ args }}

# Lower each Scala file of Scala Native library `module` (nativelib, clib, posixlib, windowslib,
# javalib, auxlib, scalalib, test-interface-sbt-defs, test-interface-common, test-interface,
# junit-runtime or all; files whose paths contain `filter`) through the own frontend and compare
# its NIR with lib-oracle's, else the published jar's; results under tmp/lib/<module>.
[group('native library'), doc("Lower a library module file by file and compare its NIR with the oracle's")]
lib-compile module filter="": fetch-libs fetch-scala-native (_build "lower nir-dump")
    python3 scripts/lib-compile.py '{{ module }}' '{{ filter }}'

# Lower `module` in one unit, as Scala Native's build compiles it (lib-compile's units with a
# `filter`), with TASTy, and compare its TASTy with lib-oracle's; results under tmp/lib/<module>
# (tasty.tsv, tasty-groups.txt, tasty-diffs/).
[group('native library'), doc("Compare the TASTy of a library module with Scala Native's")]
lib-tasty module filter="": fetch-libs fetch-scala-native (_build "lower")
    python3 scripts/lib-tasty.py '{{ module }}' '{{ filter }}'

# Build Scala Native library `module` as its published jar: our NIR, its C resources, our TASTy
# if the published jar has TASTy (javalib's into its own jar) and a manifest, in
# tmp/lib/<module>/; compare it with lib-compile's oracle and the published jar.
[group('native library'), doc("Build a library module as its published jar")]
lib-jar module: fetch-libs fetch-scala-native (_build "lower nir-dump")
    python3 scripts/lib-jar.py '{{ module }}'

# `sn-report 1800` with lib-jar's jars of `modules` (default: all but windowslib) in place of the
# published ones (tests built by `sn-build all`), their library image in tmp/cache-ours, the report
# in tmp/sn-report-ours; compare with a plain `sn-report 1800`'s in tmp/sn-report.
[group('native library'), doc("sn-report on lib-jar's jars of `modules`")]
lib-jar-report *modules: (lib-jars modules) lib-jars-report

# `lib-jar` of `modules` (default: all but windowslib), their jars beside the other published ones
# in tmp/libs-ours.
[group('native library'), doc("lib-jar of `modules`, beside the other published jars in tmp/libs-ours")]
lib-jars *modules: fetch-libs fetch-scala-native (_build "lower nir-dump")
    rm -rf tmp/libs-ours && mkdir -p tmp/libs-ours
    ln -s '{{ SCIVOLO_LIBS }}'/*.jar tmp/libs-ours/
    for m in {{ if modules == "" { NATIVE_JARS } else { modules } }}; do python3 scripts/lib-jar.py $m || exit 1; ln -sf '{{ justfile_directory() }}'/tmp/lib/$m/${m}_native0.5_3-*.jar tmp/libs-ours/; done

# `sn-report 1800` on the jars of tmp/libs-ours (`lib-jars`), as `lib-jar-report` runs it.
[group('native library')]
lib-jars-report: release
    SCIVOLO_LIBS='{{ justfile_directory() }}/tmp/libs-ours' SCIVOLO_CACHE='{{ justfile_directory() }}/tmp/cache-ours' \
        SCIVOLO_REPORT='{{ justfile_directory() }}/tmp/sn-report-ours' SCIVOLO_TIMEOUT=1800 scripts/sn-report.sh

# Compile Maven library `name` (sourcecode, geny, ujson, fansi, pprint, upickle, mainargs,
# fastparse, os-lib) from its modules' `-sources.jar` files file by file with `scivolo-aot -d`,
# compare their NIR with the published jars' and scala-cli's and run its tests/aot programs on
# jars with our NIR; results under tmp/srclib/<name>.
[group('native library'), doc("Compile a Maven library from its sources jars and compare its NIR")]
lib-source name: fetch-libs (_build "aot fetch nir-dump")
    python3 scripts/lib-source.py '{{ name }}'

# Compile Scala Native's library with Scala 3.9.0 (sbt, JDK; ADR 0046) into tmp/lib/sn,
# lib-compile's oracle in place of the published jars, which Scala 3.1.3 compiled.
[group('native library'), doc("Compile Scala Native's library with its own build, the oracle of lib-compile")]
lib-oracle: fetch-libs fetch-scala-native
    scripts/lib-oracle.sh

# Save lib-compile's results of `module` as the baseline whose worsened files it lists.
[group('native library')]
lib-baseline module:
    for m in {{ if module == "all" { LIB_MODULES } else { module } }}; do cp tmp/lib/$m/results.tsv tmp/lib/$m/baseline.tsv; done

# List the files of native/ that differ from the C resources of Scala Native's jars,
# native/scivolo left out.
[group('native library'), doc("List the files of native/ that differ from Scala Native's jars")]
native-stale:
    python3 scripts/native-stale.py

# Copy files `paths` (under scala-native/) of Scala Native's `module` jar unchanged into
# native/<module>/scala-native/.
[group('native library')]
native-vendor module +paths:
    unzip -o -q ref/libs/{{ module }}_native0.5_3-{{ NATIVE }}.jar {{ prepend("scala-native/", paths) }} -d native/{{ module }}

# List the `pub fn`s of 30+ lines with at most one doc line and their total (`--per-crate`: one
# total per crate), tests left out.
[group('source'), doc("List the long `pub fn`s with at most one doc line")]
doc-gaps *args:
    python3 scripts/doc_gaps.py {{ args }}

# Check function lengths and tuples in `pub fn` signatures against tests/style-baseline.tsv;
# `--update` re-records it.
[group('source'), doc("Check function lengths and tuples against the baseline")]
style *args:
    python3 scripts/style_check.py {{ args }}

# Run a `.scala` or `.sc` file with call and instruction counts on stderr.
[group('run')]
[no-cd]
script-profile file *args: release
    SCIVOLO_PROFILE=1 {{ justfile_directory() }}/target/release/scivolo {{ file }} {{ args }}

# Check out dotty's tests/run at the Scala version the VM runs into ref/scala3 (M4).
[group('references')]
dotty-fetch:
    test -d ref/scala3 || (git clone -q --depth 1 --branch {{ SCALA }} --filter=blob:none --sparse https://github.com/scala/scala3 ref/scala3 && git -C ref/scala3 sparse-checkout set tests/run)

# Add dotty's compiler, TASTy format, library and REPL sources to ref/scala3.
[group('references')]
dotty-sources: dotty-fetch
    git -C ref/scala3 sparse-checkout add compiler/src tasty/src library/src repl/src

# Add dotty's tests/run-macros to ref/scala3, for `just dotty-lower-report "" run-macros`.
[group('references')]
dotty-macros: dotty-fetch
    git -C ref/scala3 sparse-checkout add tests/run-macros

# Fetch the reference checkouts into ref/: dotty 3.9.0's sources and tests (ref/scala3, ref/dotty),
# Scala Native 0.5.13 (ref/scala-native) and the library jars (ref/libs).
[group('references'), doc("Fetch the reference checkouts into ref/")]
refs: dotty-sources dotty-macros syntax-fetch fetch-scala-native fetch-libs

# Compile dotty's tests/run (those whose names contain `filter`) to NIR under tmp/dotty.
[group('dotty tests')]
dotty-build filter="": dotty-fetch
    python3 scripts/dotty-tests.py build {{ filter }}

# Run the compiled dotty tests; report.md and results.tsv under tmp/dotty.
[group('dotty tests')]
dotty-report filter="": release
    python3 scripts/dotty-tests.py report {{ filter }}

# Run the dotty tests (default: all) through the Rust typer, the lowering and the VM, against
# the outcomes of dotty-report; lower-report.md and lower-results.tsv under tmp/dotty. `dir`
# another directory of dotty's tests (run-macros: `just dotty-macros`), reported in
# lower-report-<dir>.md and lower-results-<dir>.tsv.
[group('dotty tests'), doc("dotty's tests/run through the typer, the lowering and the VM")]
dotty-lower-report filter="" dir="run": release (_build "lower")
    python3 scripts/dotty-lower.py '{{ filter }}' '{{ dir }}'

# Compile the dotty tests (default: all) with scivolo-jvm and run them on `java -Xverify:all`;
# jvm-report.md and jvm-results.tsv under tmp/dotty. `dir` another directory of dotty's tests
# (run-macros: `just dotty-macros`), reported in jvm-report-<dir>.md and jvm-results-<dir>.tsv.
# `libs` a directory of library jars (`just jvm-lib-jar`'s tmp/lib-jvm/scalalib/libs): typed and
# run against its scala-library jar, reported with the suffix `-library`; a jar: only run on it,
# suffix `-library-run`.
[group('dotty tests'), doc("dotty's tests/run through scivolo-jvm on the JVM")]
dotty-jvm-report filter="" dir="run" libs="": (_build "jvm")
    python3 scripts/dotty-tests.py jvm '{{ filter }}' '{{ dir }}' '{{ libs }}'

# Compile tests/programs (default: all) with scivolo-jvm, run them on `java -Xverify:all` and
# compare with their `.jvm.check` or else `.check`; programs-results.tsv and programs-report.md
# under tmp/jvm.
[group('jvm'), doc("tests/programs through scivolo-jvm on the JVM, against their `.check`")]
programs-jvm filter="": fetch-libs (_build "jvm")
    python3 scripts/programs_jvm.py '{{ filter }}'

# Record dotty's JVM output of tests/programs NAMES (default: those with a `.jvm.check`) in their
# `.jvm.check` (scala-cli 3.9.0).
[group('jvm'), doc("Record dotty's JVM output of tests/programs")]
programs-jvm-record *names: fetch-libs
    python3 scripts/programs_jvm.py --record {{ names }}

# Link the dotty tests failing in the VM as Scala Native binaries and run them, for dotty-report.
[group('dotty tests')]
dotty-native filter="":
    python3 scripts/dotty-tests.py native {{ filter }}

# Link tests/programs (names containing `filter`) with Scala Native's toolchain against
# `lib-jar`'s jars (`ours`) or the published ones (`published`), run them and compare with their
# `.check`; results under tmp/lib-link/<mode>. With commit `since`, `published` links only the
# programs changed since and those checked by hand, all if the link's inputs changed.
[group('native library'), doc("Link the test programs with Scala Native's linker and run them")]
lib-link mode="ours" filter="" since="": fetch-libs
    python3 scripts/lib-link.py '{{ mode }}' '{{ filter }}' '{{ since }}'

# Check out scala/scala's test/junit and testkit at the standard library Scala 3.9 builds on (M5).
[group('references')]
m5-fetch:
    test -d ref/scala2 || (git clone -q --depth 1 --branch v2.13.18 --filter=blob:none --sparse https://github.com/scala/scala ref/scala2 && git -C ref/scala2 sparse-checkout set test/junit src/testkit)

# Compile scala/scala's JUnit tests, minus Scala Native's denylist, to NIR under tmp/m5.
[group('native tests')]
m5-build: m5-fetch fetch-scala-native
    python3 scripts/m5-tests.py build

# Run the M5 test classes (those whose names contain `filter`) in the VM; report under tmp/m5.
[group('native tests')]
m5-report filter="": release
    python3 scripts/m5-tests.py report {{ filter }}

# Check out dotty 3.9.0's parser sources, tests/pos, tests/neg, tests/warn and the spec into
# ref/dotty (#15); adds tests/warn to an older checkout.
[group('references')]
syntax-fetch:
    test -d ref/dotty || (git clone -q --depth 1 --branch {{ SCALA }} --filter=blob:none --sparse https://github.com/scala/scala3 ref/dotty && git -C ref/dotty sparse-checkout set compiler/src/dotty/tools/dotc/parsing compiler/src/dotty/tools/dotc/ast compiler/src/dotty/tools/dotc/util compiler/src/dotty/tools/dotc/config tests/pos tests/neg tests/warn docs/_spec docs/_docs/reference)
    test -d ref/dotty/tests/warn || git -C ref/dotty sparse-checkout add tests/warn

# Record dotty's tokens, trees or desugared trees (`mode`) for tests/pos and tests/neg under
# tmp/syntax (JVM).
[group('syntax'), doc("Record dotty's tokens, trees or desugared trees")]
syntax-oracle mode="trees" filter="": syntax-fetch
    python3 scripts/syntax-tests.py {{ mode }} oracle {{ filter }}

# Compare the Rust scanner, parser or desugaring with the recorded output; report.md and results.tsv
# under tmp/syntax/3.9.0/<mode>.
[group('syntax'), doc("Compare the scanner, parser or desugaring with the recorded output")]
syntax-report mode="trees" filter="": (_build "syntax")
    python3 scripts/syntax-tests.py {{ mode }} report {{ filter }}

# Record dotty's desugared trees of the golden tests in crates/syntax/tests/desugar (JVM).
[group('golden files')]
desugar-checks:
    python3 scripts/syntax-tests.py desugar checks crates/syntax/tests/desugar

# Record dotty's typed trees of tests/programs and tests/pos under tmp/typer (JVM).
[group('typer')]
typer-oracle filter="": syntax-fetch
    python3 scripts/typer-tests.py oracle {{ filter }}

# Compare the Rust typer, typing against the JDK, with the recorded typed trees; report.md and
# results.tsv under tmp/typer/3.9.0, and tests/programs typed against Scala Native's javalib in
# results-native.tsv.
[group('typer'), doc("Compare the typed trees with dotty's recorded ones")]
typer-report filter="": (_build "typer")
    python3 scripts/typer-tests.py report {{ filter }}

# Compile tests/from-tasty-libs with scivolo-jvm against the JVM-only jars of play-json 3.0.6,
# upickle 4.4.3, slick 3.6.1, tapir 1.14.2, munit 1.3.6, jsoniter-scala 2.43.0, enumeratum 1.9.8,
# zio-test 2.1.27, tethys 0.29.7, and tapir-refined 1.14.2 with scalatest 3.2.20 (scivolo-fetch),
# their macros lowered from TASTy in a fresh cache, and run each on `java -Xverify:all` against
# what dotty prints. Needs the network on first use. Not in `ci`.
[group('jvm'), doc("Compile and run tests/from-tasty-libs against JVM-only libraries")]
from-tasty-libs: (_build "jvm fetch")
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/from-tasty-libs && mkdir -p tmp/from-tasty-libs
    export SCIVOLO_CACHE={{ justfile_directory() }}/tmp/from-tasty-libs/cache
    status=0
    check() {
        local name=$1 main=$2 dep=$3 expected=$4 options=("${@:5}")
        local cp; cp=$(SCIVOLO_MAVEN_CACHE={{ justfile_directory() }}/tmp/cache/maven target/release/scivolo-fetch --classpath $dep)
        local entries args=(); IFS=: read -ra entries <<< "$cp"; for j in "${entries[@]}"; do args+=(--cp "$j"); done
        local start; start=$(date +%s)
        target/release/scivolo-jvm "${args[@]}" ${options[@]+"${options[@]}"} -d "tmp/from-tasty-libs/$name" "tests/from-tasty-libs/$name.scala"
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
    jsoniter=com.github.plokhotnyuk.jsoniter-scala:jsoniter-scala
    check jsoniter JsoniterMain "$jsoniter-core_3:2.43.0 $jsoniter-macros_3:2.43.0" \
        '{"id":"00000000-0000-0001-0000-000000000002","at":"2026-12-14T10:00:00Z","day":"2026-12-14","lasts":"PT1H30M","price":1.10,"n":12345678901234567890}\n{"list":[1,2],"set":[3],"map":{"x":1},"array":[1,2],"pair":[1,"two"]}\n[{"type":"Circle","r":1.5},{"type":"Rect","w":1,"h":2},{"type":"Dot"}]\n"Green"\n{"value":1,"children":[{"value":2}]}'
    check enumeratum EnumeratumMain com.beachape:enumeratum_3:1.9.8 \
        'Vector(Red, Green)\nGreen\nVector(Low, High)\nHigh\nVector(Metre, Second)\nSome(second)' \
        --scalac-option=-Yretain-trees
    check ziotest ZioTestMain dev.zio:zio-test_3:2.1.27 'true'
    check tethys TethysMain \
        'com.tethys-json:tethys-derivation_3:0.29.7 com.tethys-json:tethys-jackson213_3:0.29.7' \
        'Right(Customer(a,1,None))'
    check refined RefinedMain \
        'com.softwaremill.sttp.tapir:tapir-refined_3:1.14.2 org.scalatest:scalatest_3:3.2.20' 'Succeeded'
    echo "cache: $(du -sh "$SCIVOLO_CACHE/tasty-nir" | cut -f1)"
    exit $status

# Compile dotty's tests/neg (names containing `filter`) with scivolo-jvm and compare the errors with
# their `// error` markers; rows in tmp/neg-oracle/results.tsv (baseline: tests/neg-oracle/neg.tsv).
# tests/neg-oracle/accepted.tsv gives an accepted test its outcome. Fails on an accepted test it does
# not list, on a row of a test not accepted and, without `filter`, on a row other than in neg.tsv (outcome, and the detail of missing errors and errors elsewhere).
[group('dotty tests'), doc("dotty's tests/neg through scivolo-jvm against their `// error` markers")]
neg-oracle filter="": fetch-libs syntax-fetch (_build "jvm")
    python3 scripts/neg_oracle.py '{{ filter }}'

# Compile dotty's one-file tests/warn (names containing `filter`) with scivolo-jvm and compare the
# lines warned with their `// warn` markers; rows in tmp/warn-oracle/results.tsv. Without `filter`,
# lists the tests that differ from tests/warn-oracle/warn.tsv and fails on one that got worse;
# `--record` (as `filter`) re-records that baseline.
[group('dotty tests'), doc("dotty's tests/warn through scivolo-jvm against their `// warn` markers")]
warn-oracle filter="": fetch-libs syntax-fetch (_build "jvm")
    python3 scripts/warn_oracle.py {{ filter }}

# Compile and run the first COUNT (default 300) generated programs with givens, conversions and
# extension methods of each SEED (default 1) with dotty and scivolo-jvm, and compare what they print;
# rows in tmp/implicit-oracle/results.tsv. Fails on a difference tests/implicit-oracle/known.tsv does not
# list; `--record` updates that file, `--jvm FILE` compares another scivolo-jvm. About a minute, dotty's
# outcomes kept for the next run; for a change of the implicit search, `700 1 2 3`.
[group('dotty tests'), doc("Generated programs with implicits through dotty and scivolo-jvm")]
implicit-oracle *args: fetch-libs (_build "jvm")
    python3 scripts/implicit_oracle.py {{ args }}

# Record dotty's warnings on tests/warn into tmp/warn-oracle/dotty.tsv, which `warn-oracle` reads
# to count dotty's codes on the lines we miss (scala-cli, ~6 min).
[group('dotty tests'), doc("Record dotty's warnings on tests/warn")]
warn-oracle-dotty: syntax-fetch
    mkdir -p tmp/warn-oracle
    scala-cli run --server=false scripts/WarnOracle.scala -- ref/dotty/tests/warn tmp/warn-oracle/dotty.tsv

# Before a refactor that must not change behaviour: record the outcomes of the oracles (default:
# all) under tmp/snapshot. `typer` (typer-report), `lower` (dotty-lower-report), `tokens`,
# `trees` and `desugar` (syntax-report), `lib` (lib-compile all), and `programs`: each test
# program's result in the release VM against its `.check` file, as `just check` runs it, with a
# hash of its output.
# An oracle whose recorded dotty output or checkout is missing is skipped; its old snapshot stays.
[group('regressions'), doc("Record the oracles' outcomes before a refactor")]
snapshot *oracles: release (_build "typer lower syntax nir-dump")
    python3 scripts/snapshot.py record {{ oracles }}

# After the refactor: rerun the oracles, list the rows that differ from the snapshot as worsened,
# improved and other changes, and fail on any of them, on a skipped oracle that has a snapshot,
# and when no oracle was compared.
[group('regressions'), doc("Compare the oracles with the snapshot, failing on any difference")]
snapshot-check *oracles: release (_build "typer lower syntax nir-dump")
    python3 scripts/snapshot.py check {{ oracles }}

# After a feature: list the rows that differ from the snapshot like `snapshot-check`, without
# failing on them.
[group('regressions'), doc("List the oracles' differences from the snapshot")]
snapshot-diff *oracles: release (_build "typer lower syntax nir-dump")
    python3 scripts/snapshot.py diff {{ oracles }}

# Run the oracles of the JVM, Scala.js and native executable backends (default: all, see
# scripts/conformance.py) and compare them with their baselines tests/conformance/ORACLE.tsv: fails
# on any changed row (worsened, improved or other) and on a row not as dotty's without a note.
[group('regressions'), doc("Compare the backends' oracles with tests/conformance, failing on a changed row")]
conformance *oracles:
    python3 scripts/conformance.py check {{ oracles }}

# Rewrite the baselines of `oracles` from a run, keeping the notes of unchanged rows.
[group('regressions')]
conformance-record +oracles:
    python3 scripts/conformance.py record {{ oracles }}

# In a linked worktree (e.g. an agent's): link the main checkout's ref/ and copy the oracle data
# the snapshots read from its tmp/.
[group('references'), doc("Link ref/ and copy the oracle data into a linked worktree")]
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
[group('gitlab')]
ship msg: fmt gates lint-msrv
    git add -A
    git status --short
    git commit -q -m {{ quote(msg) }}
    git push -q -u origin HEAD

# On a clean main: set the workspace version to `version`, commit it and tag it `v<version>`.
# Pushes nothing.
[group('distribution'), doc("Set the workspace version, commit and tag it; pushes nothing")]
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
        s/"sbt-scivolo" % "[^"]*"/"sbt-scivolo" % "'"$v"'"/' README.md
    for s in "Welcome to Scivolo $v " "\"sbt-scivolo\" % \"$v\""; do
        grep -qF "$s" README.md || { echo "README.md lacks: $s"; false; }
    done
    cargo update -q --workspace
    git commit -q -am "Release $v"
    trap - ERR
    git tag -a "v$v" -m "scivolo $v"
    echo "created commit \"Release $v\" and tag v$v"

# Print REPL transcripts (default: tests/repl) as Scala 3.9's REPL answers their inputs (JVM);
# with `--write` first, rewrite each file instead.
[group('repl'), doc("Print REPL transcripts as Scala's REPL answers them")]
repl-oracle *files:
    f="{{ files }}"; [ -z "$f" -o "$f" = "--write" ] && f="$f $(ls tests/repl/*.check)"; \
    {{ oracle }} tmp/repl-oracle-ws scripts/repl-oracle -- $f

# Rewrite completion corpora (default: tests/repl-completion) with the labels Scala 3.9's REPL
# lists on Tab (JVM, JDK 21).
[group('repl'), doc("Record the completions of Scala's REPL")]
completion-oracle *files:
    f="{{ files }}"; [ -z "$f" ] && f=$(ls tests/repl-completion/*.tab); \
    {{ oracle }} tmp/completion-oracle-ws scripts/completion-oracle -- $f

# Record dotty's highlighting of tests/highlight/cases.txt in cases.check (JVM).
[group('repl')]
highlight-oracle:
    mkdir -p tmp
    {{ oracle }} tmp/highlight-oracle-ws scripts/highlight-oracle -- tests/highlight/cases.txt > tmp/highlight-cases.check
    mv tmp/highlight-cases.check tests/highlight/cases.check

# Record dotty's typed trees of the golden tests in crates/typer/tests/typed, and its `Inlined`
# trees after the `inlining` phase of those in crates/typer/tests/inlined and
# crates/macros/tests/inlined (JVM).
[group('golden files'), doc("Record dotty's typed and inlined trees of the golden tests")]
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
[group('golden files'), doc("Re-record the files recorded from dotty and fail on a difference")]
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

# Type Scala files with dotty's oracle and the Rust typer, and compare the typed trees.
[group('typer')]
typer-compare +files: (_build "typer")
    python3 scripts/typer-compare.py {{ files }}

# The Rust typer's typed trees of Scala files, or why they fall back.
[group('typer')]
typer-dump +files: (_build "typer")
    #!/usr/bin/env bash
    set -eu
    mkdir -p tmp
    list=tmp/typer-dump-{{ uuid() }}.list
    trap 'rm -f "$list"' EXIT
    printf '%s\n' {{ files }} > "$list"
    target/release/scivolo-typer-dump --list "$list"

# Lower a Scala file through the Rust frontend into NIR files in tmp/lowered/<file name>.
[group('run')]
lower file: (_build "lower")
    target/release/scivolo-lower {{ file }} tmp/lowered/$(basename {{ file }} .scala)

# Lower a Scala file through the Rust frontend and run its `main` (default: the file name) in
# the release VM, stopped after `SCIVOLO_TIMEOUT` seconds (default 60).
[group('run'), doc("Lower a Scala file and run its `main` in the release VM")]
lower-run file main="": release (lower file)
    m="{{ main }}"; [ -z "$m" ] && m=$(basename {{ file }} .scala); \
    SCIVOLO_TIMEOUT=${SCIVOLO_TIMEOUT:-60} target/release/scivolo --cp tmp/lowered/$(basename {{ file }} .scala) $m

# Compile a Scala file with scala-cli (Scala 3.9.0, JVM) into tmp/jvm/<file name>/ref, its source
# paths relative to the repository, as scivolo-jvm writes them.
[group('jvm'), doc("Compile a Scala file with dotty into tmp/jvm/<file name>/ref")]
jvm-fixture file:
    n=$(basename {{ file }} .scala); rm -rf tmp/jvm/$n/ref; \
    scala-cli --power compile -S {{ SCALA }} --server=false --quiet --workspace tmp/jvm/$n/ws \
        -O -sourceroot -O {{ justfile_directory() }} -d tmp/jvm/$n/ref {{ file }}

# Record the dependencies and used names dotty 3.9.0 reports to sbt's Zinc for the sources of
# each directory of tests/zinc (default: all) into its expected.tsv, as scivolo-jvm's
# `--zinc-api` records; the sources of its `lib` directory compiled before, on the class path.
[group('jvm'), doc("Record the dependencies dotty reports to Zinc for tests/zinc")]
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
        {{ oracle }} tmp/zinc-deps/ws scripts/zinc-deps/Record.scala \
            -- tests/zinc/$c/expected.tsv -usejavacp -cp tmp/zinc-deps/$c/lib -d tmp/zinc-deps/$c/out $files
    done

# Compile a Scala file with scivolo-jvm into tmp/jvm/<file name>/out.
[group('jvm')]
jvm-build file: (_build "jvm")
    n=$(basename {{ file }} .scala); rm -rf tmp/jvm/$n/out; target/release/scivolo-jvm -d tmp/jvm/$n/out {{ file }}

# Compare the class files of jvm-build with jvm-fixture's by scivolo-oracle; fails on a difference.
[group('jvm')]
jvm-check file: (jvm-fixture file) (jvm-build file) (_build "oracle")
    target/release/scivolo-oracle classes tmp/jvm/$(basename {{ file }} .scala)/ref tmp/jvm/$(basename {{ file }} .scala)/out

# Compare dotty's SemanticDB file of each Scala file under PATHS with scivolo-jvm's, one compile
# per file; options `--platform js|native` (scivolo-js, scivolo-aot -d), `--fields N,N` (default:
# the whole file), `--text`. Shows metap's diff.
[group('jvm'), doc("Compare dotty's SemanticDB files with ours")]
semanticdb-cmp *args: (_build "jvm js aot")
    python3 scripts/semanticdb_cmp.py {{ args }}

# Record dotty's SemanticDB files of tests/semanticdb for crates/jvm/tests/semanticdb.rs.
[group('jvm')]
semanticdb-record:
    python3 scripts/semanticdb_cmp.py --record tests/semanticdb

# Run jvm-check over tests/programs and tests/jvm (default: all; FILTER a substring of
# `suite/program`) into tmp/jvm-check: programs same / differ, class files by first change.
[group('jvm'), doc("jvm-check over tests/programs and tests/jvm")]
jvm-check-report filter="": fetch-libs (_build "jvm oracle")
    python3 scripts/jvm_check_report.py '{{ filter }}'

# The Scala.js version of the libraries scivolo-js compiles against and of the linker (versions.env).
scalajs_version := env("UPSTREAM_SCALAJS")

# The scala-js-cli scala-cli 1.14.0 loads for `--js`: it finds none of 1.23.0.
scalajs_cli_version := "1.22.0"

# The library jars a Scala.js program is linked with.
scalajs_libs := "ref/libs/scalajs-javalib-" + scalajs_version + ".jar ref/libs/scalajs-library_2.13-" + scalajs_version + ".jar ref/libs/scalajs-scalalib_2.13-" + SCALA + ".jar"

# Compile a Scala file, or the Scala files of a directory, with dotty for Scala.js into
# tmp/js/<out, else the file or directory name>/ref, against the class path directory `cp` if
# given, its source URIs relative to the repository, as scivolo-js writes them.
[group('js'), doc("Compile with dotty for Scala.js into tmp/js/<name>/ref")]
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
[group('js'), doc("Record dotty's Scala.js IR of a program of tests/js")]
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
[group('js'), doc("Compile with scivolo-js into tmp/js/<name>/out")]
js-build file: (_build "js")
    n=$(basename {{ file }} .scala); rm -rf tmp/js/$n/out; \
    if [ -d {{ file }} ]; then fs=$(ls {{ file }}/*.scala); cp={{ file }}/$n.cp; else fs={{ file }}; cp=$(dirname {{ file }})/$n.cp; fi; \
    jars=$([ -f $cp ] && sed -e '/\//!s|^|ref/libs/|' -e 's|^|--cp |' $cp || true); \
    target/release/scivolo-js $jars --scalac-option=-scalajs-mapSourceURI:file://{{ justfile_directory() }}/ \
        -d tmp/js/$n/out $fs

# Compare the Scala.js IR of js-build with js-fixture's, byte for byte, and print the printed
# IR's differences; fails on a difference.
[group('js'), doc("Compare the Scala.js IR of js-build with js-fixture's")]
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
[group('references')]
fetch-scala-js-ld:
    scripts/fetch-scala-js-ld.sh >/dev/null

# Link js-build's Scala.js IR of `file` with the Scala.js libraries into
# tmp/js/<file or directory name>/js/main.js, which runs `main`'s `main` method; `mode` is fast
# (fastLinkJS) or full (fullLinkJS, through Closure). The IR is checked first.
[group('js'), doc("Link js-build's IR into tmp/js/<name>/js/main.js")]
js-link file main mode="fast": fetch-libs (js-build file)
    n=$(basename {{ file }} .scala); rm -rf tmp/js/$n/js; mkdir -p tmp/js/$n/js; \
    $(scripts/fetch-scala-js-ld.sh) -q -c --noStdlib {{ if mode == "full" { "-u" } else { "-f" } }} \
        -z tmp/js/$n/js -mm {{ main }}.main tmp/js/$n/out {{ scalajs_libs }}

# Run js-link's program under node and compare its output with tests/js/<name>/<name>.check if
# there is one (where Scala.js prints otherwise, e.g. `6.0` as `6`), else with the file's `.check`.
[group('js'), doc("Run js-link's program under node and check its output")]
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
[group('dotty tests'), doc("dotty's tests/neg-scalajs through scivolo-js")]
neg-scalajs-report filter="": fetch-libs (_build "js")
    python3 scripts/neg_scalajs.py ref/scala3-tests/neg-scalajs target/release/scivolo-js '{{ filter }}'

# Compile dotty's tests/run (names containing `filter`) with scivolo-js, honouring their
# `// scalajs:` markers, link them in `mode` (fast or full), run them under node and compare with
# their `.check`; dotty-results-<mode>.tsv and dotty-report-<mode>.md under tmp/js.
[group('dotty tests'), doc("dotty's tests/run through scivolo-js under node")]
dotty-js-report filter="" mode="fast": fetch-libs (_build "js")
    python3 scripts/dotty_js.py '{{ filter }}' {{ mode }} $(scripts/fetch-scala-js-ld.sh) \
        {{ scalajs_libs }}

# Compile the Scala.js 1.23.0 test suite (fetched into tmp/scala-js-1.23.0) with scivolo-js and
# with dotty 3.9.0 (`dotty=cached`: dotty's rows of the last run), link each with a JUnit runner,
# run its test classes under node; files.tsv, classes.tsv and report.md under tmp/js/sjs-suite.
[group('js'), doc("The Scala.js test suite through scivolo-js and dotty")]
sjs-suite-report dotty="fresh": fetch-libs (_build "js")
    nice python3 scripts/sjs_suite.py $(scripts/fetch-scala-js-suite.sh) $(scripts/fetch-scala-js-ld.sh) \
        {{ scalajs_libs }} ref/libs/scalajs-junit-test-runtime_2.13-{{ scalajs_version }}.jar \
        ref/libs/scalajs-test-interface_2.13-{{ scalajs_version }}.jar {{ if dotty == "cached" { "--dotty-cached" } else { "" } }}

# Compile tests/programs (names containing `filter`) with scivolo-js, link them in `mode` (fast or
# full), run them under node and compare with their `.check`, and each that does not pass with
# dotty's Scala.js output of it; results under tmp/js.
[group('js'), doc("tests/programs through scivolo-js under node, against their `.check`")]
programs-js filter="" mode="fast": fetch-libs (_build "js")
    python3 scripts/programs_js.py '{{ filter }}' {{ mode }} $(scripts/fetch-scala-js-ld.sh) \
        {{ scalajs_libs }}

# Record what the program tests/js/`name` (its Scala files), else tests/jvm/`name`, prints when
# dotty compiles it for Scala.js (js-fixture), linked by scala-js-ld and run under node, as
# tests/js/`name`/`name`.check; `main` its object.
[group('js'), doc("Record what a program of tests/js prints when dotty compiles it")]
js-dotty-check name main: fetch-libs
    #!/usr/bin/env bash
    set -euo pipefail
    src=tests/js/{{ name }}
    ls "$src"/*.scala >/dev/null 2>&1 || src=tests/jvm/{{ name }}
    just js-fixture "$src"
    rm -rf tmp/js/{{ name }}/refjs; mkdir -p tmp/js/{{ name }}/refjs tests/js/{{ name }}
    $(scripts/fetch-scala-js-ld.sh) -q -c --noStdlib -f -z tmp/js/{{ name }}/refjs -mm {{ main }}.main \
        tmp/js/{{ name }}/ref {{ scalajs_libs }}
    node tmp/js/{{ name }}/refjs/main.js > tmp/js/{{ name }}/refjs/{{ name }}.check
    mv tmp/js/{{ name }}/refjs/{{ name }}.check tests/js/{{ name }}/{{ name }}.check

# Print the Scala.js IR files (or the .sjsir files in directories) `paths` as Scala.js prints them.
[group('js')]
[positional-arguments]
js-print +paths:
    {{ sjsir }} print "$@"

# Fail unless Scala.js IR files `a` and `b` hold the same class but for the orders dotty takes from
# hash sets of member names (static forwarders, exported members of Scala classes).
[group('js'), doc("Fail unless two Scala.js IR files hold the same class")]
js-same a b:
    {{ sjsir }} same {{ a }} {{ b }}

# Compile Scala's library (`module`: scalalib) file by file with scivolo-jvm (the files whose paths
# contain `filter`) and compare each class file through javap with dotty's, which compiles the
# whole library once with its options but without the optimizer.
[group('jvm'), doc("Compile Scala's library with scivolo-jvm and compare the class files")]
jvm-lib-compile module filter="": fetch-libs (_build "jvm")
    python3 scripts/jvm_lib_compile.py '{{ module }}' '{{ filter }}'

# Pack the last full jvm-lib-compile's class files and TASTy into tmp/lib-jvm/<module>/libs as the
# published scala-library jar is laid out (ADR 0123), for `just dotty-jvm-report "" run <libs>`.
[group('jvm'), doc("Pack jvm-lib-compile's output as a scala-library jar")]
jvm-lib-jar module="scalalib":
    python3 scripts/jvm_lib_jar.py '{{ module }}'

# Compile Scala 3's compiler with scivolo-jvm in one run against its dependencies (not its
# published jar), its Java sources with javac, pack the class files into
# tmp/compiler-jar/scala3-compiler_3-3.9.0.jar and verify them on `java -Xverify:all` (#223).
[group('jvm'), doc("Compile Scala 3's compiler with scivolo-jvm into a verified jar")]
compiler-jar: (_build "jvm")
    python3 scripts/compiler_jar.py

# Build Scala 3.9.0's library and compiler from their sources with scivolo-jvm and run hello
# world with the new compiler (examples/bootstrap-scala-compiler, #330); work files in tmp/bootstrap.
[group('jvm'), doc("Build Scala's library and compiler with scivolo-jvm and run the result")]
bootstrap *args: fetch-libs (_build "jvm")
    python3 examples/bootstrap-scala-compiler/bootstrap.py --scivolo-jvm target/release/scivolo-jvm --work tmp/bootstrap {{ args }}

# Compile dotty's tests/run (those whose names contain `filter`) with the published compiler jar
# and with compiler-jar's, run them on the JVM and compare; dotty-run.md under tmp/compiler-jar.
[group('dotty tests'), doc("dotty's tests/run with the published compiler jar and with compiler-jar's")]
dotty-compiler-report filter="":
    python3 scripts/dotty_compiler.py '{{ filter }}'

# Compile dotty's tests/`dir` (run or run-macros; those whose names contain `filter`) with the
# published compiler jar and with bootstrap's jars on its library of `stage` (1 or 2), run them on
# the JVM and compare; dotty-run.md under tmp/bootstrap/report/DIR-STAGE (#368).
[group('dotty tests'), doc("dotty's tests with the published compiler jar and with bootstrap's")]
bootstrap-report filter="" dir="run" stage="1": fetch-libs dotty-macros
    python3 scripts/dotty_compiler.py --jars tmp/bootstrap/jars --dir {{ dir }} --work tmp/bootstrap/report/{{ dir }}-{{ stage }} \
        {{ if stage == "2" { "--library tmp/bootstrap/jars/scala-library-stage2-" + SCALA + ".jar" } else { "" } }} '{{ filter }}'

# Compare the TASTy files of jvm-build with jvm-fixture's by meaning (ADR 0153), printing a diff by
# dotty's TastyPrinter of those that differ; fails on a difference.
[group('jvm'), doc("Compare the TASTy files of jvm-build with jvm-fixture's")]
jvm-tasty file: (jvm-fixture file) (jvm-build file)
    python3 scripts/jvm-tasty.py tmp/jvm/$(basename {{ file }} .scala)/ref tmp/jvm/$(basename {{ file }} .scala)/out

# Compile a Scala file with scivolo-jvm and run its `main` (default: the file name capitalized) on
# `java -Xverify:all` in the en-US locale; compare its output with the `.check` file beside it, if any.
[group('jvm'), doc("Compile a Scala file with scivolo-jvm and run it on the JVM")]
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
[group('native tests')]
sn-run *filters: release
    scripts/sn-run.sh {{ filters }}

# The per-group Scala Native test report, each group stopped after `timeout` seconds.
[group('native tests')]
sn-report timeout="300": release
    SCIVOLO_TIMEOUT={{ timeout }} scripts/sn-report.sh

[group('gates')]
release:
    cargo build -q --release -p scivolo -p scivolo-fetch

# Build the release binaries of the crates scivolo-NAME of the space-separated `names`.
_build names:
    cargo build -q --release {{ prepend("-p scivolo-", names) }}

# Download the library jars (Scala Native's, the Scala standard library) from Maven Central
# into ref/libs.
[group('references'), doc("Download the library jars into ref/libs")]
fetch-libs:
    scripts/fetch-libs.sh

# Let dotc decide the subtype pairs of crates/tasty's fixture (scala-cli).
[group('golden files')]
subtype-oracle:
    scripts/subtype-oracle.py

# Let dotc compute lub, join and glb, base types and member types of crates/tasty's fixture
# types (scala-cli).
[group('golden files'), doc("Let dotc compute the type operations of crates/tasty's fixtures")]
type-oracle:
    scripts/type-oracle.py

# Compile the library of inline methods that crates/typer/tests/inlined/libbodies.scala calls.
[group('golden files')]
inline-fixture:
    scala-cli --power package --library --server=false -S {{ SCALA }} crates/typer/tests/inlined/lib/*.scala -o crates/typer/tests/inlined/lib/lib.jar -f

# Compile tests/jvm/javajar/legacy and each directory of tests/jvm/scala2 with Scala 2.13 into the
# jar of Scala 2 class files beside its sources; guard.jar gets the object classes of
# Swapped.scala, whose methods' erasures differ from its pickle's.
[group('golden files'), doc("Rebuild the Scala 2 jars of tests/jvm")]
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
[group('typer'), doc("Count what the Scala 2 pickles of jars enter and refuse")]
scala2-report +jars:
    #!/usr/bin/env bash
    set -euo pipefail
    cp=(); for j in {{jars}}; do cp+=(--cp "$j"); done
    cargo run -q --release -p scivolo-jvm -- --scala2-report "${cp[@]}" -d tmp/scala2-report \
        | sed -E 's/^(class|member): .*(of a jar|implicit member `[^`]*`): /\1: /; s/`[^`]*`/_/g' \
        | sort | uniq -c | sort -rn

# Compile the macro library tests/macros/lib with Scala Native into tests/macros/lib/macros.jar:
# NIR and TASTy, as a `--dep` jar holds them, and the class files dotty's oracle runs (javac's of
# its Java sources); and into tests/macros/lib/macros-jvm.jar, the same without NIR, as a JVM-only
# library ships; then `legacy-fixture`, `legacy331-fixture` and `retain-trees-fixture`.
[group('golden files'), doc("Rebuild the macro library jars of tests/macros/lib")]
macro-fixture: && legacy-fixture legacy331-fixture retain-trees-fixture
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/macro-fixture
    {{ sn_compile }} \
        --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} \
        --workspace tmp/macro-fixture/ws -d tmp/macro-fixture/out tests/macros/lib/Macros.scala \
        tests/macros/lib/EmptyPackage.scala tests/macros/lib/Retained.scala \
        tests/macros/lib/Annotated.scala tests/macros/lib/Extending.scala tests/macros/lib/Inlined.scala \
        tests/macros/lib/Unions.scala tests/macros/lib/Overridden.scala tests/macros/lib/Universal.scala \
        tests/macros/lib/PackageObjects.scala tests/macros/lib/Parking.scala tests/macros/lib/Locals.scala \
        tests/macros/lib/SplicedMembers.scala tests/macros/lib/*.java
    javac --release 17 -d tmp/macro-fixture/out tests/macros/lib/*.java
    rm -f tests/macros/lib/macros.jar tests/macros/lib/macros-jvm.jar
    (cd tmp/macro-fixture/out && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/macros.jar . -i '*/' '*.nir' '*.tasty' '*.class')
    (cd tmp/macro-fixture/out && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/macros-jvm.jar . -i '*/' '*.tasty' '*.class')

# Compile tests/macros/lib/Scala31.scala with Scala Native and Scala 3.1.3, whose quotes go
# through `unpickleExpr`, into tests/macros/lib/scala31.jar (NIR and TASTy); Scala 3.1 reads only
# JDK 17's class files.
[group('golden files'), doc("Rebuild tests/macros/lib/scala31.jar with Scala 3.1.3")]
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
[group('golden files'), doc("Rebuild tests/macros/lib/legacy33.jar with Scala 3.3.3")]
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

# Compile tests/macros/lib/RetainTrees.scala, whose macros call dotty's compiler, for the JVM
# with dotty and its compiler on the class path, into tests/macros/lib/retaintrees.jar (TASTy).
[group('golden files'), doc("Rebuild tests/macros/lib/retaintrees.jar with dotty")]
retain-trees-fixture:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/macro-fixture/ws-retain tmp/macro-fixture/out-retain tests/macros/lib/retaintrees.jar
    scala-cli --power compile --quiet --scala 3.9.0 --server=false \
        --dep org.scala-lang:scala3-compiler_3:3.9.0 \
        --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} \
        --workspace tmp/macro-fixture/ws-retain -d tmp/macro-fixture/out-retain \
        tests/macros/lib/RetainTrees.scala
    (cd tmp/macro-fixture/out-retain && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/retaintrees.jar . -i '*/' '*.tasty')

# Compile tests/macros/lib/Legacy331.scala for the JVM with Scala 3.3.1, whose quote patterns
# list their type variables in another order (as slick 3.6.1's), into
# tests/macros/lib/legacy331.jar.
[group('golden files'), doc("Rebuild tests/macros/lib/legacy331.jar with Scala 3.3.1")]
legacy331-fixture:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/macro-fixture/ws331 tmp/macro-fixture/out331 tests/macros/lib/legacy331.jar
    scala-cli --power compile --quiet --scala 3.3.1 --server=false \
        --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} \
        --workspace tmp/macro-fixture/ws331 -d tmp/macro-fixture/out331 tests/macros/lib/Legacy331.scala
    (cd tmp/macro-fixture/out331 && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/legacy331.jar . -i '*/' '*.tasty' '*.class')

# Compile tests/macros/lib/Legacy31.scala for the JVM with Scala 3.1.3, whose calls of constructors
# with only using clauses have a leading `()` (as verify 1.0.0's), into tests/macros/lib/legacy31.jar.
[group('golden files'), doc("Rebuild tests/macros/lib/legacy31.jar with Scala 3.1.3")]
legacy31-fixture:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf tmp/macro-fixture/ws31-jvm tmp/macro-fixture/out31-jvm tests/macros/lib/legacy31.jar
    scala-cli --power compile --quiet --scala 3.1.3 --jvm 17 --server=false \
        --scalac-option -sourceroot --scalac-option {{ justfile_directory() }} \
        --workspace tmp/macro-fixture/ws31-jvm -d tmp/macro-fixture/out31-jvm tests/macros/lib/Legacy31.scala
    (cd tmp/macro-fixture/out31-jvm && zip -q -X -r {{ justfile_directory() }}/tests/macros/lib/legacy31.jar . -i '*/' '*.tasty' '*.class')

# Rebuild the checked-in libs/javalib-tasty-NATIVE.jar with `lib-jar javalib`, the TASTy we
# pickle from javalib's sources.
[group('native library'), doc("Rebuild the checked-in javalib TASTy jar with lib-jar")]
javalib-tasty: (lib-jar "javalib")
    cp tmp/lib/javalib/javalib-tasty-{{ NATIVE }}.jar libs/

# Rebuild the checked-in libs/jdk-stubs.jar, the TASTy of libs/jdk-stubs as scivolo-jvm writes
# it (a JDK 21) but that of JdkMemberDeclarations.scala and JdkConstants.scala, and
# libs/jdk-declarations.jar, that of JdkDeclarations.scala, JdkMemberDeclarations.scala and
# JdkConstants.scala under jdk-declarations/ and that of JdkClasses.scala and JdkClassConstants.scala.
[group('native library'), doc("Rebuild the checked-in jars of the JDK stubs")]
jdk-stubs: (_build "jvm")
    #!/usr/bin/env bash
    set -euo pipefail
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
[group('native library'), doc("Compare the TASTy of jdk-stubs with dotty's")]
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
[group('references')]
fetch-scala-native:
    scripts/fetch-scala-native.sh

# Build the relocatable distribution tmp/dist/scivolo-<version>-<target>/ (bin/, lib/) and its
# .tar.gz.
[group('distribution'), doc("Build the relocatable distribution under tmp/dist")]
dist:
    python3 scripts/dist.py build

# Check that the Rust crates in the distributed programs have allowed licences and their texts.
[group('distribution')]
licences-check:
    python3 scripts/dist.py licences

# Run hello.scala through each program of a copy of the distribution, without the workspace's
# jars or caches, 30 s per step.
[group('distribution'), doc("Run hello.scala through each program of a copy of the distribution")]
dist-check:
    python3 scripts/dist.py check

# Check that no Linux program or library of the distribution needs a glibc later than Debian 12's.
[group('distribution')]
dist-glibc-check:
    python3 scripts/dist.py glibc

# sbt's global base for building the sbt plugin: without the user's global sbt settings and
# plugins (tmp/sbt-global instead of ~/.sbt/1.0).
sbt_plugin_global := justfile_directory() / "tmp/sbt-global"

# Run the sbt plugin's scripted tests (sbt-plugin/plugin/src/sbt-test) with the distribution: all in
# sbt 1, those of the group `sbt-scivolo` in sbt 2; with `test`, its test `sbt-scivolo/<test>` in both.
[group('distribution'), doc("Run the sbt plugin's scripted tests with the distribution")]
sbt-plugin-test test="*": dist
    cd sbt-plugin && SCIVOLO_HOME="$(python3 ../scripts/dist.py path)" sbt -batch -Dsbt.global.base={{ sbt_plugin_global }} {{ if test == "*" { "plugin/scripted" } else { "'plugin/scripted sbt-scivolo/" + test + "'" } }} "++ 3.x" "plugin/scripted sbt-scivolo/{{ test }}"

# Publish the sbt 1 and sbt 2 plugins and their compiler bridge to the local Ivy repository, as the
# workspace version, with `-SNAPSHOT` outside its release tag.
[group('distribution'), doc("Publish the sbt plugins to the local Ivy repository")]
sbt-plugin-publish-local:
    cd sbt-plugin && sbt -batch -Dsbt.global.base={{ sbt_plugin_global }} +publishLocal

# Sign the sbt 1 and sbt 2 plugins and their compiler bridge with gpg's default key into the bundle
# sbt-plugin/target/sonatype-staging/<version>, made anew, failing on a POM without `<scm>`; with
# `release=true`, also upload the bundle to Maven Central and release it (credentials:
# SONATYPE_USERNAME, SONATYPE_PASSWORD).
[group('distribution'), doc("Sign the sbt plugins for Maven Central; release=true publishes them")]
sbt-plugin-publish release="false":
    rm -rf sbt-plugin/target/sonatype-staging
    cd sbt-plugin && sbt -batch -Dsbt.global.base={{ sbt_plugin_global }} +publishSigned
    ! find sbt-plugin/target/sonatype-staging -name '*.pom' -exec grep -L '<scm>' {} + | grep .
    {{ if release == "true" { "cd sbt-plugin && sbt -batch -Dsbt.global.base=" + sbt_plugin_global + " sonatypeBundleRelease" } else { "" } }}

# Run sbt with the commands `args` in the sbt project `dir`, the distribution as SCIVOLO_HOME;
# Firefox, which browser tests start, runs headless; sbt 2 runs in the foreground, without its client.
[group('distribution'), doc("Run sbt in project `dir` with the distribution")]
[positional-arguments]
sbt-try dir *args:
    home="$(python3 scripts/dist.py path)" && cd "$1" && shift && MOZ_HEADLESS=true SCIVOLO_HOME="$home" sbt -batch --server "$@"

# Build and test the open-source projects of tests/projects, all or those of `args`, with the sbt
# plugin and the distribution, compared with their recorded results; `--dotty` compiles with dotty,
# `--record` records, `--tests` also tests the compile-only ones. The report is tmp/projects/report.md.
[group('distribution'), doc("Build and test the open-source projects of tests/projects")]
projects *args: dist sbt-plugin-publish-local
    python3 scripts/projects.py {{ args }}

# `projects` with the distribution tarball and the published plugin an earlier job left in tmp/dist
# and the local Ivy repository.
[group('ci'), doc("Test the open-source projects with a distribution built before")]
ci-projects *args:
    tar -xzf "$(python3 scripts/dist.py path).tar.gz" -C tmp/dist
    python3 scripts/projects.py {{ args }}

# Whether `ci` runs the release `check`: SCIVOLO_RELEASE_CHECK, `true` when unset.
release_check := env_var_or_default("SCIVOLO_RELEASE_CHECK", "true")

# Everything a pipeline job runs; the cache it leaves holds only the entries it used. The
# browser's module is linted, built and tested on Linux only, `check` only when `release_check`.
[group('ci'), doc("Everything a pipeline job runs")]
ci: target-trim cache-mark fetch-libs fetch-scala-js-ld native-stale gates test-portable script-test licences-check style
    if [ "{{ os() }}" = linux ]; then "{{ just_executable() }}" web-lint web-test; fi
    if [ "{{ release_check }}" = true ]; then "{{ just_executable() }}" check; fi
    "{{ just_executable() }}" cache-prune

# The size of target/ in KiB above which `target-trim` removes it in CI.
target_limit_kib := "20000000"

# In CI, run `cargo clean` when target/ is larger than `target_limit_kib`.
[group('ci')]
target-trim:
    if [ -n "${CI:-}" ] && [ -d target ] && [ "$(du -sk target | cut -f1)" -gt {{ target_limit_kib }} ]; then \
        cargo clean; \
    fi

# Mark the time from which `cache-prune` counts cache entries as used.
[group('ci')]
cache-mark:
    mkdir -p tmp
    touch tmp/cache-mark

# Remove the library images, snapshots, compiled scripts and AOT units not used since `cache-mark`.
[group('ci')]
cache-prune:
    find tmp/cache -mindepth 1 -maxdepth 2 ! -newer tmp/cache-mark \( -path 'tmp/cache/libs-*' \
        -o -path 'tmp/cache/snap-*' -o -path 'tmp/cache/scripts/*' -o -path 'tmp/cache/aot-units/*' \) \
        -prune -exec rm -rf {} +

# Scala Native's whole unit-test suite, as the pipeline's suite job runs it.
[group('ci')]
ci-suite: fetch-libs fetch-scala-native (sn-build "all") (sn-report "1800")

# The library checks of the scheduled pipeline, all run, then failing if one failed: `lib-oracle`
# unless tmp/lib/sn is complete, `lib-compile all` against the baselines of tests/lib,
# `lib-jar-report` against `ci-suite`'s report and, beside `ci-suite` and the report at a lower
# priority, `lib-link` of the published jars (with commit `since`, of the programs changed since),
# then ours.
[group('ci'), doc("The library checks of the scheduled pipeline")]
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
[group('gates')]
script-test:
    python3 -m unittest discover -s scripts -p '*_test.py'

# The three gates that must pass before every commit.
[group('gates')]
gates: fmt-check lint test

# Apply formatting.
[group('gates')]
fmt:
    cargo fmt --all

# Check formatting without writing.
[group('gates')]
fmt-check:
    cargo fmt --all -- --check

# Lint every target, warnings denied.
[group('gates')]
lint *args:
    cargo clippy --workspace --all-targets {{ locked }} {{ args }} -- -D warnings

# Lint with the minimum Rust release (`rust-version`).
[group('gates')]
lint-msrv:
    rustup run 1.97.0 cargo clippy --workspace --all-targets -- -D warnings

# Run the whole test suite: by cargo-nextest when installed (test binaries in parallel, then the
# doctests), else by `cargo test`.
[group('gates'), doc("Run the whole test suite")]
test *args:
    if cargo nextest --version >/dev/null 2>&1; then \
        cargo nextest run --workspace --no-tests=pass {{ locked }} {{ args }} && \
        cargo test --workspace --doc {{ locked }}; \
    else \
        cargo test --workspace {{ locked }} {{ args }}; \
    fi

# Lint the VM's portable mode (ADR 0127) and run its heap's, the REPL transcripts' and its own tests.
[group('gates')]
test-portable:
    cargo clippy -p scivolo-repl --features portable --all-targets {{ locked }} -- -D warnings
    cargo test -p scivolo-vm --features portable {{ locked }} --lib heap::portable
    if cargo nextest --version >/dev/null 2>&1; then \
        cargo nextest run -p scivolo-repl --features portable {{ locked }} --test scripted --test portable --test portable_stress; \
    else \
        cargo test -p scivolo-repl --features portable {{ locked }} --test scripted --test portable --test portable_stress; \
    fi

# Lint the browser's module in portable mode.
[group('web')]
web-lint:
    cargo clippy -p scivolo-web --features portable --all-targets {{ locked }} -- -D warnings

# The browser's module, built by a rustup toolchain, which has the wasm32 target.
web_wasm := "target/wasm32-unknown-unknown/web/web.wasm"

# Build the browser's module (crates/web) into `web_wasm`, with rustup's toolchain of the
# `rustc` version on the PATH, installed with the wasm32 target if missing.
[group('web'), doc("Build the browser's module")]
web-build:
    #!/usr/bin/env bash
    set -euo pipefail
    tc="$(rustc --version | cut -d' ' -f2)"
    rustup toolchain install "$tc" --profile minimal --target wasm32-unknown-unknown >/dev/null
    RUSTC="$(rustup which --toolchain "$tc" rustc)" "$(rustup which --toolchain "$tc" cargo)" \
        build -p scivolo-web --lib --profile web --target wasm32-unknown-unknown {{ locked }}

# Run the REPL transcripts, the time limit and the refusals in the browser's module under node.
[group('web')]
web-test: web-build
    node web/test.mjs {{ web_wasm }} "$(cargo run -q -p scivolo-web --bin scivolo-web-image {{ locked }})" tests/repl

# Build the browser REPL into `dir`: `index.html` and a directory named by the hash of the other
# files (module, gzipped library image, scripts, style), which `index.html` loads.
# `python3 -m http.server -d tmp/web-dist 8000` serves it at http://localhost:8000.
[group('web'), doc("Build the browser REPL into `dir`")]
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
[group('gitlab')]
mr-create title target="main" *flags:
    glab mr create --source-branch "$(git branch --show-current)" --target-branch '{{ target }}' --title '{{ title }}' --description "$(cat tmp/mr.md)" {{ flags }}

# Create an issue with comma-separated `labels`, described by tmp/issue.md.
[group('gitlab')]
issue-create title labels:
    glab issue create --title '{{ title }}' --label '{{ labels }}' --description "$(cat tmp/issue.md)"

# Replace the description of issue `id` with the text in tmp/issue.md.
[group('gitlab')]
issue-update id:
    glab issue update {{ id }} --description "$(cat tmp/issue.md)"

# Comment on issue `id` with the text in tmp/issue.md.
[group('gitlab')]
issue-note id:
    glab issue note {{ id }} --message "$(cat tmp/issue.md)"
