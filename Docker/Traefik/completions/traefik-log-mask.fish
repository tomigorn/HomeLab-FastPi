# fish completion for traefik-log-mask. Install: ln -s <this file> ~/.config/fish/completions/traefik-log-mask.fish
complete -c traefik-log-mask -f
complete -c traefik-log-mask -n "__fish_is_first_arg" -a run -d "mask live + rotated logs in place"
complete -c traefik-log-mask -n "__fish_is_first_arg" -a filter -d "stdin to stdout, for .gz files"
complete -c traefik-log-mask -n "__fish_is_first_arg" -s h -l help -d "usage"
complete -c traefik-log-mask -n "__fish_seen_subcommand_from run" -l dir -r -F -d "log folder"
complete -c traefik-log-mask -n "__fish_seen_subcommand_from run" -l state -r -F -d "state file"
complete -c traefik-log-mask -n "__fish_seen_subcommand_from run" -l min-age -x -d "seconds before a rotated file is masked"
