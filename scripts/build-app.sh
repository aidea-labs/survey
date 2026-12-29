#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

npm --prefix web ci
npm --prefix web run build
cargo build --locked --release --package survey-server --target-dir "$root/target"

# Everything under dist is generated. Package a runnable server and its assets.
package_dir="$root/dist/survey-app"
rm -rf "$package_dir"
mkdir -p "$package_dir/web"
cp "$root/target/release/survey-server" "$package_dir/"
cp -R "$root/web/dist/." "$package_dir/web/"
cp "$root/LICENSE" "$package_dir/LICENSE"

printf 'Built %s\nTo run: %s/survey-server\n' "$package_dir" "$package_dir"
