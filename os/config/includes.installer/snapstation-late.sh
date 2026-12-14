#!/bin/sh
# Wird am Ende der Installation ausgeführt (d-i preseed/late_command).
T=/target

# Paketquellen: Debian 13 inkl. Sicherheits-Updates und Backports (Treiber)
rm -f $T/etc/apt/sources.list
mkdir -p $T/etc/apt/sources.list.d
cat >$T/etc/apt/sources.list.d/debian.sources <<'SRC'
Types: deb
URIs: http://deb.debian.org/debian
Suites: trixie trixie-updates trixie-backports
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg

Types: deb
URIs: http://security.debian.org/debian-security
Suites: trixie-security
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
SRC
rm -f $T/etc/apt/sources.list.d/*.list

# Hostname
echo snapstation >$T/etc/hostname
sed -i '/^127\.0\.1\.1/d' $T/etc/hosts
printf '127.0.1.1\tsnapstation.local snapstation\n' >>$T/etc/hosts

# Sprache Deutsch (live-build entfernt das Locale-Archiv aus dem Image)
echo 'LANG=de_DE.UTF-8' >$T/etc/locale.conf
in-target locale-gen

# Kein sichtbares Bootmenü, Startbildschirm statt Textmeldungen.
# (Die Initramfs baut der Installer danach ohnehin neu – beim Entfernen der Live-Pakete.)
mkdir -p $T/etc/default/grub.d
cat >$T/etc/default/grub.d/snapstation.cfg <<'GRUB'
GRUB_DISTRIBUTOR="SnapStation"
GRUB_TIMEOUT=0
GRUB_TIMEOUT_STYLE=hidden
GRUB_CMDLINE_LINUX_DEFAULT="quiet splash loglevel=3 vt.global_cursor_default=0 consoleblank=0"
GRUB_DISABLE_OS_PROBER=true
GRUB
in-target update-grub

# Wartungskonto: Passwort bei der ersten Anmeldung ändern
in-target chage -d 0 wartung

date -u +%Y-%m-%dT%H:%MZ >$T/etc/snapstation-installed
exit 0
