#!/bin/sh
# The service is never enabled here: the user does that in the app.
[ -d /run/systemd/system ] || exit 0
systemctl daemon-reload || :
# After an upgrade, move a running service to the new version.
systemctl try-restart hyperkey.service || :
