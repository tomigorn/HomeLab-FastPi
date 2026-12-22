complete -c account-expiry.sh -f
complete -c account-expiry.sh -n __fish_use_subcommand -a status -d 'end dates of accounts and open invites'
complete -c account-expiry.sh -n __fish_use_subcommand -a run -d 'disable accounts past their end date'
complete -c account-expiry.sh -n __fish_use_subcommand -a set -d 'end date of an account: <username> <date|none>'
complete -c account-expiry.sh -n __fish_use_subcommand -a set-invite -d 'end date for an invite: <invite> <date|none>'
complete -c account-expiry.sh -n '__fish_seen_subcommand_from run' -l dry-run -d 'show who would be disabled, change nothing'
complete -c account-expiry.sh -s h -l help -d 'usage'
