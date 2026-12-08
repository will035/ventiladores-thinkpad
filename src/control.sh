set -eu
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
fan=/proc/acpi/ibm/fan
mode=$1
duration=$2
case "$mode" in max|turbo|auto) ;; *) exit 2 ;; esac
case "$duration" in 0|60|180|300) ;; *) exit 2 ;; esac
[[ $(cat /sys/module/thinkpad_acpi/parameters/fan_control) == Y && -w $fan ]] || { echo "Control ThinkPad no disponible." >&2; exit 1; }
# Same lock as control-ventilador.sh. Open in append mode to avoid truncation.
exec 9>>/run/lock/t14s-manual-fan.lock
flock -n 9 || { echo "Otro proceso controla el ventilador. Cierra primero la sesión manual." >&2; exit 1; }
restore() {
    local failed=0
    echo 'level auto' > "$fan" || failed=1
    systemctl start thinkfan.service || failed=1
    systemctl is-active --quiet thinkfan.service || failed=1
    if (( failed )); then
        echo "No se pudo confirmar la restauración. Revisa thinkfan.service." >&2
        return 1
    fi
    echo "Thinkfan activo. Control automático restaurado."
}
if [[ $mode == auto ]]; then restore; exit; fi
systemctl is-active --quiet thinkfan.service || { echo "Thinkfan está inactivo. Usa Automático antes de iniciar una sesión." >&2; exit 1; }
level=7
[[ $mode != turbo ]] || level=full-speed
trap 'restore || exit 1' EXIT
trap 'exit 1' HUP INT TERM
systemctl stop thinkfan.service
echo 'watchdog 15' > "$fan"
end=$((SECONDS + duration))
while (( duration == 0 || SECONDS < end )); do
    echo "level $level" > "$fan"
    if [[ ${announced:-0} == 0 ]]; then echo "Sesión manual activa."; announced=1; fi
    # EOF (window closed), or a line from the Automatic button, ends the session.
    if IFS= read -r -t 2 _; then break; else rc=$?; fi
    (( rc > 128 )) || break
done
