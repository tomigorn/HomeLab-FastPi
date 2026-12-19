complete -c blueprints-validate.sh -F
complete -c blueprints-validate.sh -l container -x -a 'authentik-server authentik-worker' -d 'container to validate in'
complete -c blueprints-validate.sh -s h -l help -d 'usage'
