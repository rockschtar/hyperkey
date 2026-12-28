#!/bin/sh
# rpm passes the number of versions left (0 = removal), deb passes a word.
case "$1" in
    0 | remove) ;;
    *) exit 0 ;;
esac
[ -d /run/systemd/system ] || exit 0
systemctl disable --now hyperkey.service || :
