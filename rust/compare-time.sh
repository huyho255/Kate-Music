#!/usr/bin/env bash
# Compile the original Kotlin source and compare its real output to the Rust APK formatter.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cat >"$tmp/Main.kt" <<'KT'
import com.mochyy.mochymusic.utils.makeTimeString
fun main(args: Array<String>) { println(makeTimeString(args.firstOrNull()?.toLongOrNull())) }
KT
kotlinc ../app/src/main/kotlin/com/mochyy/mochymusic/utils/StringUtils.kt "$tmp/Main.kt" -include-runtime -d "$tmp/test.jar"
cp src/time.rs "$tmp/"
cat >"$tmp/main.rs" <<'RS'
mod time;
fn main() {
    println!("{}", time::time(std::env::args().nth(1).and_then(|s|s.parse().ok()).unwrap_or(-1)));
}
RS
rustc "$tmp/main.rs" -o "$tmp/port"
mkdir "$tmp/suite"
for t in -1 0 999 1000 60000 3599999 3600000 3661000 86399999 86400000 90061000; do
    printf '{"name":"t%s","args":["%s"]}\n' "$t" "$t"
done >"$tmp/cases.jsonl"
rust-anything app record "$tmp/suite" --inputs "$tmp/cases.jsonl" --no-traps -- java -Duser.language=en -jar "$tmp/test.jar"
rust-anything app replay "$tmp/suite" --build "$tmp/port"
