#!/usr/bin/env bash
set -euo pipefail
UX=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
mode=${1:?specify ubuntu or pure}
root=${2:?specify overlay root}
bin=${3:?specify built binary directory}
case "$mode" in ubuntu|pure) ;; *) exit 2 ;; esac
install -D -m 0755 "$bin/stripped/vm-init-$mode" "$root/usr/local/sbin/vm-init"
install -D -m 0755 "$bin/stripped/resolute-x86-ux" "$root/usr/bin/resolute-x86-ux"
for app in vm-share tty-resize vm-top vm-doctor; do
    ln -sfn resolute-x86-ux "$root/usr/bin/$app"
done
if [ "$mode" = ubuntu ]; then
    install -D -m 0755 "${4:?specify the x86 yash3 binary}" "$root/usr/local/bin/yash3"
    install -D -m 0755 "$bin/stripped/resolute-apt" "$root/usr/local/bin/resolute-apt"
    install -D -m 0644 "$UX/overlay/resolute-shellrc" "$root/etc/resolute-shellrc"
    mkdir -p "$root/etc/resolute/services.d" "$root/data"
    for app in apt vm-service; do ln -sfn resolute-x86-ux "$root/usr/bin/$app"; done
    mkdir -p "$root/usr/sbin"
    ln -sfn ../bin/resolute-x86-ux "$root/usr/sbin/poweroff"
else
    install -D -m 0755 "$bin/stripped/vm-init-pure" "$root/usr/sbin/init"
    install -D -m 0755 "$bin/stripped/resolute-rescue" "$root/usr/local/sbin/resolute-rescue"
    install -D -m 0755 "$bin/stripped/resolute-rescue" "$root/usr/bin/sh"
    install -D -m 0755 "$bin/stripped/resolute-https" "$root/usr/lib/resolute/resolute-https"
    for app in vi fetch wget; do ln -sfn resolute-x86-ux "$root/usr/bin/$app"; done
fi
