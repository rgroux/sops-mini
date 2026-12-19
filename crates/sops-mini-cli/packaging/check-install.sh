#!/bin/sh
# Installs a sops-mini package in the current system (a Debian or RHEL-like container) with dpkg or
# rpm, which also check that no dependency is missing, and checks it:
# installed files, `--version`, and an age round trip with a test key of the repository.
# Usage: check-install.sh PACKAGE.deb|PACKAGE.rpm KEY_FILE
set -eu
package=$1
key_file=$2

case "$package" in
    *.deb) dpkg -i "$package" >/dev/null ;;
    *.rpm) rpm -i "$package" ;;
    *) echo "not a .deb nor a .rpm: $package" >&2; exit 1 ;;
esac

for file in /usr/bin/sops-mini /usr/share/bash-completion/completions/sops-mini \
    /usr/share/fish/vendor_completions.d/sops-mini.fish; do
    test -e "$file" || { echo "missing: $file" >&2; exit 1; }
done
ls /usr/share/man/man1/sops-mini.1* >/dev/null
ls /usr/share/zsh/*/_sops-mini >/dev/null

sops-mini --version
recipient=$(sed -n 's/^# public key: //p' "$key_file")
work=$(mktemp -d)
printf 'password: s3cret\n' > "$work/secrets.yaml"
sops-mini encrypt -i --age "$recipient" "$work/secrets.yaml"
grep -q 'ENC\[AES256_GCM' "$work/secrets.yaml"
SOPS_AGE_KEY_FILE=$key_file sops-mini decrypt "$work/secrets.yaml" | grep -qx 'password: s3cret'
echo "ok: $package"
