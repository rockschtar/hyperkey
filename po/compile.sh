#!/bin/sh
# Writes the translated files to a directory. For `cargo run`: po/compile.sh target
set -eu
cd "$(dirname "$0")/.."
out=${1:?usage: compile.sh DIRECTORY}
id=io.github.rockschtar.hyperkey

mkdir -p "$out"
while read -r lang; do
    mkdir -p "$out/share/locale/$lang/LC_MESSAGES"
    msgfmt --check --output-file="$out/share/locale/$lang/LC_MESSAGES/hyperkey.mo" "po/$lang.po"
done <po/LINGUAS
msgfmt --desktop --template="packaging/$id.desktop" -d po --output-file="$out/$id.desktop"
msgfmt --xml --template="packaging/$id.policy" -d po --output-file="$out/$id.policy"
