#!/bin/sh
# Installs, reinstalls and removes the package from dist/ in a clean container:
# packaging/test.sh rpm fedora:44
set -eu
format=${1:?usage: test.sh rpm|deb IMAGE}
image=${2:?usage: test.sh rpm|deb IMAGE}

if [ "${3:-}" != --inside ]; then
    cd "$(dirname "$0")/.."
    echo "== $image"
    exec docker run --rm --security-opt label=disable -v "$PWD/dist:/dist:ro" \
        -v "$PWD/packaging/test.sh:/test.sh:ro" "$image" sh /test.sh "$format" "$image" --inside \
        "$(tr '\n' ' ' <po/LINGUAS)"
fi

languages=${4:?}
fail() { echo "FAILED: $*" >&2; cat /tmp/log >&2; exit 1; }
quiet() { "$@" >/tmp/log 2>&1 || fail "$*"; }
called() { grep -qx -- "$1" /tmp/calls || fail "expected: systemctl $1"; }
not_called() { ! grep -q -- "$1" /tmp/calls || fail "unexpected: systemctl $1"; }

export DEBIAN_FRONTEND=noninteractive
if [ "$format" = rpm ]; then
    install() { quiet dnf -y install /dist/*.rpm; }
    reinstall() { quiet dnf -y reinstall /dist/*.rpm; }
    # Asks the package, as minimal images do not install translations.
    files() { rpm -qlp /dist/*.rpm; }
    remove() { quiet dnf -y remove --no-autoremove hyperkey; }
else
    quiet apt-get update
    install() { quiet apt-get install -y --no-install-recommends /dist/*.deb; }
    reinstall() { quiet apt-get install -y --reinstall /dist/*.deb; }
    files() { dpkg-deb -c /dist/*.deb; }
    remove() { quiet apt-get remove -y hyperkey; }
fi

# Without systemd running, as in an image build.
install
for program in hyperkey hyperkey-daemon; do
    ldd "/usr/bin/$program" >/tmp/log
    ! grep -q 'not found' /tmp/log || fail "missing libraries for $program"
done
quiet hyperkey-daemon devices
quiet systemd-analyze verify /usr/lib/systemd/system/hyperkey.service
quiet command -v pkexec
for lang in $languages; do
    files | grep -q "/usr/share/locale/$lang/LC_MESSAGES/hyperkey.mo" ||
        fail "missing translation for $lang"
done
echo "ok: installed programs start"

remove
[ ! -e /usr/bin/hyperkey ] || fail "files left after removal"

# Pretend that systemd is running and record what the scripts ask of it.
mkdir -p /run/systemd/system
systemctl=$(command -v systemctl)
rm "$systemctl"
printf '#!/bin/sh\necho "$@" >>/tmp/calls\n' >"$systemctl"
chmod +x "$systemctl"

: >/tmp/calls; install
called daemon-reload
not_called 'enable.*hyperkey'
echo "ok: installing does not enable the service"

: >/tmp/calls; reinstall
called 'try-restart hyperkey.service'
not_called 'disable.*hyperkey'
echo "ok: upgrading restarts a running service"

: >/tmp/calls; remove
called 'disable --now hyperkey.service'
echo "ok: removing stops the service"
