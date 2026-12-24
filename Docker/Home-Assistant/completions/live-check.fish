complete -c live-check -f
complete -c live-check -n __fish_use_subcommand -a trigger -d 'fire an automation, check the entity, restore it'
complete -c live-check -n __fish_use_subcommand -a login -d 'real canary SSO login, fails on a finalize page'
complete -c live-check -s h -l help -d 'show help'
complete -c live-check -n '__fish_seen_subcommand_from trigger; and test (count (commandline -opc)) -eq 2' -a '(grep -oE "\"entity_id\": ?\"automation\.[a-z0-9_]+\"" /home/pi/Projects/Docker/Home-Assistant/config/.storage/core.entity_registry | grep -oE "automation\.[a-z0-9_]+")' -d automation
complete -c live-check -n '__fish_seen_subcommand_from trigger; and test (count (commandline -opc)) -eq 3' -a '(grep -oE "\"entity_id\": ?\"(switch|light|input_boolean)\.[a-z0-9_]+\"" /home/pi/Projects/Docker/Home-Assistant/config/.storage/core.entity_registry | grep -oE "[a-z_]+\.[a-z0-9_]+\$")' -d entity
complete -c live-check -n '__fish_seen_subcommand_from trigger; and test (count (commandline -opc)) -eq 4' -a 'on off' -d state
