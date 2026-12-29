#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
package_dir="$root/dist/survey-app"
if [ ! -x "$package_dir/survey-server" ]; then
    printf '%s\n' 'Build the application first with scripts/build-app.sh.' >&2
    exit 1
fi

log=$(mktemp)
pid=''
cleanup() {
    if [ -n "$pid" ]; then
        kill -INT "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    fi
    rm -f "$log"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

# Bind a free loopback port and run from a different CWD, demonstrating the
# packaged executable finds its adjacent web assets without a path override.
(
    cd "$package_dir/.."
    unset SURVEY_UI_DIR
    SURVEY_ADDR=127.0.0.1:0 exec "$package_dir/survey-server"
) >"$log" 2>&1 &
pid=$!

base=''
attempt=0
while [ "$attempt" -lt 50 ]; do
    base=$(sed -n 's/^Survey listening on //p' "$log" | head -n 1)
    if [ -n "$base" ]; then
        break
    fi
    if ! kill -0 "$pid" 2>/dev/null; then
        break
    fi
    attempt=$((attempt + 1))
    sleep 0.1
done

if [ -z "$base" ]; then
    cat "$log" >&2
    printf '%s\n' 'Packaged server failed to start.' >&2
    exit 1
fi

[ "$(curl --noproxy '*' -fsS --max-time 5 "$base/healthz")" = "ok" ]
html=$(curl --noproxy '*' -fsS --max-time 5 "$base/")
printf '%s\n' "$html" | grep -q '<div id="root"></div>'
asset=$(printf '%s\n' "$html" | sed -n 's/.*src="\([^"]*\.js\)".*/\1/p' | head -n 1)
[ -n "$asset" ]
curl --noproxy '*' -fsS --max-time 5 "$base$asset" >/dev/null
code=$(curl --noproxy '*' -sS --max-time 5 -o /dev/null -w '%{http_code}' "$base/not-present")
[ "$code" = "404" ]
printf '%s\n' 'Survey app smoke test passed.'
