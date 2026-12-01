#!/bin/bash
# Double-click in the Finder to install or update Sheaf; it opens in Terminal. See README.md in this folder.
cd "$(dirname "$0")" || exit 1
bash ./install.sh "$@"
status=$?
echo
read -r -p "Press Return to close this window. " _
exit $status
