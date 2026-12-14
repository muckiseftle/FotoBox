# SnapStation: Wartungsmenü nach der Anmeldung an einer Text-Konsole öffnen.
case "$(tty 2>/dev/null)" in
    /dev/tty[0-9]*)
        if [ -z "${SNAPSTATION_MENU:-}" ] && id -nG 2>/dev/null | grep -qw sudo; then
            export SNAPSTATION_MENU=1
            /usr/sbin/snapstation-menu
        fi
        ;;
esac
