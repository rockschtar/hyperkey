#!/bin/sh
# Run after changing texts: collects them and updates all po files.
# Needs gettext 0.24 or later (Rust support) and polkit's development files.
set -eu
cd "$(dirname "$0")/.."
export LC_ALL=C.UTF-8

xgettext --files-from=po/POTFILES.in --from-code=UTF-8 --output=po/hyperkey.pot \
    --keyword=n_ --add-location=file --add-comments=Translators --package-name=hyperkey \
    --msgid-bugs-address=https://github.com/rockschtar/hyperkey/issues
# The date would change on every run.
sed -i '/^"POT-Creation-Date:/d' po/hyperkey.pot

while read -r lang; do
    msgmerge --quiet --update --backup=none --no-fuzzy-matching --add-location=file \
        "po/$lang.po" po/hyperkey.pot
    printf '%s: ' "$lang"
    msgfmt --check --statistics --output-file=/dev/null "po/$lang.po"
done <po/LINGUAS
