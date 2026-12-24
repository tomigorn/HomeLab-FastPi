# bash completion for live-check: trigger and login, then for trigger automations, entities and on/off from the HA entity registry.
_live_check() {
  local cur=${COMP_WORDS[COMP_CWORD]} reg=/home/pi/Projects/Docker/Home-Assistant/config/.storage/core.entity_registry words
  case $COMP_CWORD in
    1) words='trigger login --help' ;;
    2) [[ ${COMP_WORDS[1]} == trigger ]] && words=$(grep -oE '"entity_id": ?"automation\.[a-z0-9_]+"' "$reg" | grep -oE 'automation\.[a-z0-9_]+') ;;
    3) [[ ${COMP_WORDS[1]} == trigger ]] && words=$(grep -oE '"entity_id": ?"(switch|light|input_boolean)\.[a-z0-9_]+"' "$reg" | grep -oE '[a-z_]+\.[a-z0-9_]+"$' | tr -d '"') ;;
    4) [[ ${COMP_WORDS[1]} == trigger ]] && words='on off' ;;
  esac
  mapfile -t COMPREPLY < <(compgen -W "$words" -- "$cur")
}
complete -F _live_check live-check
