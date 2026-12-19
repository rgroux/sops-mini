# fish completion for sops-mini
set -l commands decrypt edit encrypt recipients updatekeys
complete -c sops-mini -f
complete -c sops-mini -n "not __fish_seen_subcommand_from $commands" -a decrypt -d 'Decrypt a file'
complete -c sops-mini -n "not __fish_seen_subcommand_from $commands" -a edit -d 'Edit a file in $SOPS_EDITOR / $EDITOR'
complete -c sops-mini -n "not __fish_seen_subcommand_from $commands" -a encrypt -d 'Encrypt a clear file'
complete -c sops-mini -n "not __fish_seen_subcommand_from $commands" -a recipients -d 'List the recipients of a file'
complete -c sops-mini -n "not __fish_seen_subcommand_from $commands" -a updatekeys -d 'Set the recipients of a file from .sops.yaml'
complete -c sops-mini -n "__fish_seen_subcommand_from $commands" -F
complete -c sops-mini -l age -x -d 'age recipients, comma-separated'
complete -c sops-mini -l allow-mixed-pq -d 'Allow post-quantum and classic age recipients in one file'
complete -c sops-mini -l config -r -F -d '.sops.yaml to use'
complete -c sops-mini -l encrypted-regex -x -d 'New files: encrypt only the values with a key matching REGEX'
complete -c sops-mini -s h -l help -d 'Show the help'
complete -c sops-mini -s i -l in-place -d 'Write the result to FILE instead of standard output'
complete -c sops-mini -l input-type -x -a 'yaml json toml binary' -d 'Input type'
complete -c sops-mini -l output-type -x -a 'yaml json toml binary' -d 'Output type'
complete -c sops-mini -s q -l quiet -d 'Do not show warnings'
complete -c sops-mini -l unencrypted-regex -x -d 'New files: leave clear the values with a key matching REGEX'
complete -c sops-mini -l vault-transit -x -d 'OpenBao / Vault Transit keys, comma-separated'
complete -c sops-mini -s V -l version -d 'Show the version'
complete -c sops-mini -s y -l yes -d 'updatekeys: do not ask for confirmation'
