#!/bin/sh
set -eu

run_id=$1
attempts=10
pause=${PAUSE:-60}

state() {
    gh run view "$run_id" --json status,conclusion,attempt,jobs --jq '
        [.jobs[] | select(.conclusion | IN("success", "skipped", "neutral") | not)
            | select(any(.steps[]; .name == "every part passed" and .conclusion == "failure") | not)] as $left
        | if .status != "completed" then (if any($left[]; .status == "queued") then "queued" else "started" end)
          elif .conclusion == "failure" and $left != [] and all($left[]; .steps == []) then "unstarted \(.attempt)"
          else "ended" end'
}

newest() {
    gh run view "$run_id" --json event,headBranch --jq '.event, .headBranch' | {
        read -r event && read -r branch &&
            gh run list --workflow ci.yml --event "$event" --branch "$branch" --limit 1 --json databaseId \
                --jq '.[0].databaseId // error("GitHub lists no run of the branch")'
    }
}

ask() {
    "$1" || {
        sleep "$pause"
        "$1"
    }
}

while :; do
    now=$(ask state)
    case "$now" in
        unstarted*)
            attempt=${now#unstarted }
            latest=$(ask newest)
            if [ "$latest" != "$run_id" ]; then
                echo "a newer run took the place of run $run_id"
                exit
            fi
            if [ "$attempt" -ge "$attempts" ]; then
                echo "no runner took the jobs of run $run_id in $attempt attempts: re-run them with \`gh run rerun $run_id --failed\`"
                exit
            fi
            gh run rerun "$run_id" --failed
            echo "re-running the jobs of run $run_id that never started (attempt $((attempt + 1)) of $attempts)"
            ;;
        queued) ;;
        *)
            echo "the jobs of run $run_id have $now"
            exit
            ;;
    esac
    sleep "$pause"
done
