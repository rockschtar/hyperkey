#!/bin/sh
# Builds dist/*.rpm or dist/*.deb in a container: packaging/build.sh rpm|deb
set -eu
cd "$(dirname "$0")/.."

format=${1:-}
case "$format" in
    rpm | deb) ;;
    *) echo "usage: $0 rpm|deb" >&2; exit 1 ;;
esac

if [ "${2:-}" = --inside ]; then
    export CARGO_HOME="$PWD/target/$format/cargo"
    cargo build --release --locked --target-dir "target/$format"
    export BIN="target/$format/release"
    VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
    # Newest glibc symbol version that the programs really need.
    GLIBC=$(objdump -T "$BIN/hyperkey" "$BIN/hyperkey-daemon" |
        sed -n 's/.*GLIBC_\([0-9.]*\).*/\1/p' | sort -Vu | tail -1)
    export VERSION GLIBC

    # Translated files, and a package entry for each language.
    export STAGE="target/$format/stage"
    po/compile.sh "$STAGE"
    {
        cat packaging/nfpm.yaml
        while read -r lang; do
            mo="share/locale/$lang/LC_MESSAGES/hyperkey.mo"
            printf '  - { src: "%s", dst: "/usr/%s", file_info: { mode: 0644 } }\n' "$STAGE/$mo" "$mo"
        done <po/LINGUAS
    } >"$STAGE/nfpm.yaml"

    mkdir -p dist
    rm -f dist/*."$format"
    exec nfpm package --config "$STAGE/nfpm.yaml" --packager "$format" --target dist/
fi

docker build -q -t "hyperkey-build-$format" -f "packaging/Dockerfile.$format" packaging
# label=disable: SELinux would otherwise deny access to the project folder.
exec docker run --rm --user "$(id -u):$(id -g)" --security-opt label=disable \
    -e HOME=/tmp -v "$PWD:/work" -w /work "hyperkey-build-$format" \
    packaging/build.sh "$format" --inside
