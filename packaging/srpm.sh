#!/bin/sh
# Writes a source rpm for COPR: packaging/srpm.sh OUTDIR [GIT_REF]
# Without a ref it uses the release tag that matches the version in Cargo.toml.
# Needs git, cargo and rpm-build, and network access to download the crates.
set -eu
cd "$(dirname "$0")/.."
out=${1:?usage: srpm.sh OUTDIR [GIT_REF]}
mkdir -p "$out"
out=$(cd "$out" && pwd)

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
ref=${2:-refs/tags/$version}
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

git archive --format=tar.gz --prefix="hyperkey-$version/" \
    --output="$work/hyperkey-$version.tar.gz" "$ref"
tar -xzf "$work/hyperkey-$version.tar.gz" -C "$work"
(
    cd "$work/hyperkey-$version"
    cargo vendor --locked --quiet vendor >/dev/null
    tar -cJf "$work/hyperkey-$version-vendor.tar.xz" vendor
)
sed "s/@VERSION@/$version/" packaging/hyperkey.spec >"$work/hyperkey.spec"
{
    echo "* $(LC_ALL=C TZ=UTC git log -1 --date=format-local:'%a %b %d %Y' --format=%cd "$ref")" \
        "rockschtar <87191+rockschtar@users.noreply.github.com> - $version-1"
    echo "- Release notes: https://github.com/rockschtar/hyperkey/releases/tag/$version"
} >>"$work/hyperkey.spec"
rpmbuild -bs --define "_sourcedir $work" --define "_srcrpmdir $out" "$work/hyperkey.spec"
