#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

# Build tools and type declarations are needed even under NODE_ENV=production.
npm --prefix web ci --include=dev
npm --prefix web run build

# Cargo knows the actual artifact path, including any explicitly chosen target.
messages=$(mktemp)
trap 'rm -f "$messages"' EXIT
trap 'exit 1' HUP INT TERM
cargo build --locked --release --package survey-server --target-dir "$root/target" \
    --message-format=json-render-diagnostics >"$messages"
executable=$(node -e '
    const fs = require("node:fs");
    const messages = fs.readFileSync(process.argv[1], "utf8")
        .split(/\r?\n/).filter(Boolean).map(line => JSON.parse(line));
    const artifacts = messages.filter(message =>
        message.reason === "compiler-artifact" &&
        message.target.name === "survey-server" &&
        message.target.kind.includes("bin") &&
        message.executable);
    if (artifacts.length !== 1) {
        console.error("Expected exactly one survey-server executable from Cargo.");
        process.exit(1);
    }
    process.stdout.write(artifacts[0].executable);
' "$messages")
[ -f "$executable" ]

# Everything under dist is generated. Package a runnable server and its assets.
package_dir="$root/dist/survey-app"
rm -rf "$package_dir"
mkdir -p "$package_dir/web"
cp "$executable" "$package_dir/"
cp -R "$root/web/dist/." "$package_dir/web/"
cp "$root/LICENSE" "$package_dir/LICENSE"

printf 'Built %s\nTo run: %s/%s\n' "$package_dir" "$package_dir" "$(basename "$executable")"
