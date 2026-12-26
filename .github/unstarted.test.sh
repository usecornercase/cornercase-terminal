#!/bin/sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export FAKE="$root" PAUSE=0
mkdir "$root/bin"
export PATH="$root/bin:$PATH"

cat >"$root/bin/gh" <<'GH'
#!/bin/sh
set -eu
if [ -s "$FAKE/answers" ]; then
    answer=$(head -n 1 "$FAKE/answers")
    sed -i.bak 1d "$FAKE/answers"
    [ "$answer" = yes ] || exit 1
fi
case "$1 $2" in
    "run view" | "run list") file="$FAKE/$2" ;;
    "run rerun")
        echo "$*" >>"$FAKE/reruns"
        exit
        ;;
esac
while [ "$1" != --jq ]; do shift; done
query=$2
if [ "$file" = "$FAKE/view" ] && [ "${query#*headBranch}" = "$query" ] && [ -s "$FAKE/next" ]; then
    head -n 1 "$FAKE/next" >"$file"
    sed -i.bak 1d "$FAKE/next"
fi
jq -r "$query" "$file"
GH
chmod +x "$root/bin/gh"

job() { printf '{"status":"%s","conclusion":"%s","steps":%s}' "$1" "$2" "$3"; }
run() {
    printf '{"event":"pull_request","headBranch":"topic","status":"%s","conclusion":"%s","attempt":%s,"jobs":[%s,%s]}\n' \
        "$1" "$2" "$3" "$(job completed success '[{}]')" "$4"
}

never=$(job completed cancelled '[]')
broken=$(job completed failure '[{}]')
waiting=$(job queued "" '[]')
running=$(job in_progress "" '[{}]')
passed=$(job completed success '[{}]')
gate=$(job completed failure '[{"name":"every part passed","conclusion":"failure"}]')

github_answers() { echo "$1" | tr ' ' '\n' >"$root/answers"; }

expect() {
    name=$1 reruns=$2 said=$3
    : >"$root/reruns"
    cat >"$root/next"
    out=$("$here/unstarted.sh" 42 2>&1) || out="exit $?: $out"
    count=$(grep -cx 'run rerun 42 --failed' "$root/reruns" || true)
    case "$out" in *"$said"*) ;; *) count="$count, and said: $out" ;; esac
    if [ "$count" = "$reruns" ]; then
        echo "ok: $name"
    else
        echo "FAILED: $name: $reruns re-runs expected, got $count" | tee -a "$root/failed"
    fi
    rm -f "$root/answers"
}

echo '[{"databaseId":42}]' >"$root/list"
{
    run completed failure 1 "$never"
    run queued "" 2 "$waiting"
    run in_progress "" 2 "$running"
} | expect "a job no runner took runs again and is left alone once it starts" 1 started
{
    run completed failure 1 "$never"
    run completed failure 2 "$never"
    run completed success 3 "$passed"
} | expect "it runs again as often as no runner takes it" 2 ended
{
    run completed failure 9 "$never"
    run completed failure 10 "$never"
} | expect "it stops at the tenth attempt" 1 "in 10 attempts"
github_answers no
run completed success 1 "$passed" | expect "a look GitHub does not answer is tried again" 0 ended
github_answers "no no"
run completed success 1 "$passed" | expect "but only once" 0 "exit 1"
for unanswered in "yes no" "yes yes no"; do
    github_answers "$unanswered"
    {
        run completed failure 1 "$never"
        run completed success 2 "$passed"
    } | expect "so is a look for a newer run ($unanswered)" 1 ended
done
github_answers "yes no no"
run completed failure 1 "$never" | expect "which is never taken for one" 0 "exit 1"
run completed failure 1 "$broken" | expect "a job that failed in a step is left alone" 0 ended
run completed failure 1 "$never,$broken" | expect "so is one that never started beside it" 0 ended
{
    run completed failure 1 "$never,$gate"
    run completed success 2 "$passed"
} | expect "a job that only gathers the others does not count as one that failed" 1 ended
run completed failure 1 "$broken,$gate" | expect "nor does it hide one that did" 0 ended
run completed cancelled 1 "$never" | expect "a run a newer push cancelled is left alone" 0 ended
echo '[{"databaseId":43}]' >"$root/list"
run completed failure 1 "$never" | expect "a run with a newer one is left alone" 0 "newer run"
echo '[]' >"$root/list"
run completed failure 1 "$never" | expect "an empty list is no newer run" 0 "GitHub lists no run"

[ ! -e "$root/failed" ]
