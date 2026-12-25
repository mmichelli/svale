#!/usr/bin/env bash
# Model-check every configuration.  Usage: spec/check.sh /path/to/tla2tools.jar
# Fails if any promise is broken.
set -u
JAR=$(realpath "${1:?path to tla2tools.jar}"); cd "$(dirname "$0")"
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT; bad=0
for c in Meeting MeetingLive Archive Agenda; do
  module=${c%Live}
  java -Xmx6g -XX:+UseParallelGC -cp "$JAR" tlc2.TLC -noGenerateSpecTE -workers auto \
       -metadir "$dir/$c" -config $c.cfg $module > "$dir/$c.out" 2>&1
  if [ $? = 0 ]; then echo "holds   $c  $(grep -oE '[0-9,]+ distinct states found' "$dir/$c.out" | tail -1)"
  else echo "BROKEN  $c"; grep -vE '^Progress' "$dir/$c.out" | tail -60; bad=1; fi
done
exit $bad
