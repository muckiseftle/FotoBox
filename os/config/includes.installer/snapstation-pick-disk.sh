#!/bin/sh
# Wählt das Installationsziel: interne SSD (NVMe bevorzugt), niemals USB-
# Datenträger oder das Installationsmedium selbst. Findet sich nichts
# Passendes, fragt der Installer wie gewohnt nach.
media=$(awk '$2 == "/cdrom" { sub("/dev/", "", $1); print $1 }' /proc/mounts | head -n 1)
best=""
best_rank=0
best_size=0
for sys in /sys/block/*; do
    n=${sys##*/}
    case "$n" in loop* | ram* | sr* | fd* | dm-* | md* | zram* | nbd*) continue ;; esac
    [ "$(cat "$sys/removable" 2>/dev/null)" = 1 ] && continue
    case "$(readlink -f "$sys")" in */usb*) continue ;; esac
    if [ -n "$media" ]; then
        case "$media" in "$n"*) continue ;; esac
    fi
    size=$(cat "$sys/size" 2>/dev/null || echo 0)
    # mindestens 8 GiB (Sektoren à 512 Byte)
    [ "$size" -ge 16777216 ] || continue
    case "$n" in nvme*) rank=3 ;; sd* | vd*) rank=2 ;; *) rank=1 ;; esac
    if [ "$rank" -gt "$best_rank" ] || { [ "$rank" -eq "$best_rank" ] && [ "$size" -gt "$best_size" ]; }; then
        best=$n
        best_rank=$rank
        best_size=$size
    fi
done
if [ -n "$best" ]; then
    logger -t snapstation "Installationsziel: /dev/$best (Medium: ${media:-?})"
    debconf-set partman-auto/disk "/dev/$best"
    debconf-set grub-installer/bootdev "/dev/$best"
else
    logger -t snapstation "kein internes Laufwerk erkannt – Installer fragt nach"
fi
