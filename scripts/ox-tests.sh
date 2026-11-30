#!/usr/bin/env bash
# Compiles Ox 1.1.1's core and its ScalaTest suite with scivolo-jvm and, as the oracle, the suite
# with scala-cli 3.9.0 against the published jar; runs both suites on JDK 21 and compares them.
# usage: scripts/ox-tests.sh [OUT]   (default tmp/ox-tests; needs target/release/scivolo-jvm)
set -uo pipefail
o=${1:-tmp/ox-tests}; src=$o/ox; ver=1.1.1
jvm=target/release/scivolo-jvm
tests_timeout=900

[ -d $src ] || git clone -q --depth 1 --branch v$ver https://github.com/softwaremill/ox.git $src 2> /dev/null
rm -rf $o/lib $o/test $o/reftest; mkdir -p $o/lib $o/test $o/reftest

published=$(coursier fetch -q --intransitive com.softwaremill.ox:core_3:$ver)
deps=$(coursier fetch -q com.softwaremill.ox:core_3:$ver org.scalatest:scalatest_3:3.2.20 \
  org.apache.pekko:pekko-stream_3:2.0.0 org.reactivestreams:reactive-streams-tck-flow:1.0.4 \
  | grep -v -F "$published")
args=(); for j in $(echo "$deps" | grep -v -E '/(scala3-library_3|scala-library)[-/]'); do args+=(--cp "$j"); done
depcp=$(echo $deps | tr ' ' ':')

nice $jvm "${args[@]}" --leave-out-refused -d $o/lib $(find $src/core/src/main -name '*.scala') > $o/lib.log 2>&1; e=$?
n=$(find $src/core/src/main -name '*.scala' | wc -l); r=$(grep -E '^[^ ]+\.scala: ' $o/lib.log | cut -d: -f1 | sort -u | wc -l)
echo "core:  exit $e, $((n - r)) of $((n)) files compiled, $((r)) refused"

helpers=$(find $src/core/src/test -name '*.scala' -not -name '*Test.scala')
nice $jvm "${args[@]}" --cp $o/lib -d $o/test $helpers > $o/test.log 2>&1 || echo "test helpers refused"
: > $o/refused.txt
for f in $(find $src/core/src/test -name '*Test.scala' | sort); do
  nice $jvm "${args[@]}" --cp $o/lib --cp $o/test -d $o/test $f > $o/one.log 2>&1 || echo "$f: $(head -1 $o/one.log)" >> $o/refused.txt
done
n=$(find $src/core/src/test -name '*Test.scala' | wc -l); r=$(wc -l < $o/refused.txt)
echo "tests: $((n - r)) of $((n)) files compiled one by one, $((r)) refused ($o/refused.txt)"
nice scala-cli compile -q --server=false -S 3.9.0 --jvm 21 --classpath "$published:$depcp" -O -nowarn -O -color:never \
  -d $o/reftest $src/core/src/test > $o/reftest.log 2>&1
echo "oracle tests: compile exit $?"

# Runs the suites in DIR with the Ox classes in LIB, writes OUT.out and prints its summary.
run() {
  perl -e "alarm $tests_timeout; exec @ARGV" nice java -cp "$1:$2:$depcp" org.scalatest.tools.Runner -R $1 -oWD > $3.out 2>&1
  echo "$(basename $3): exit $?, $(grep -E '^Suites: ' $3.out | tail -1); $(grep -E '^Tests: ' $3.out | tail -1)"
  grep -E '\*\*\* FAILED \*\*\*|\*\*\* ABORTED \*\*\*' $3.out | sed -E 's/ \([0-9]+ milliseconds?\)//' | sort > $3.failed
}
run $o/test $o/lib $o/ours
run $o/reftest $published $o/oracle
diff $o/oracle.failed $o/ours.failed > $o/failed.diff && echo "same failures" || echo "failures differ: $o/failed.diff"
