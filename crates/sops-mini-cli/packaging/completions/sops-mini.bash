# bash completion for sops-mini
_sops_mini() {
    local cur prev
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    local commands="decrypt edit encrypt keygen recipients set unset updatekeys"
    local options="--add-age --add-vault-transit --age --allow-mixed-pq --classic --config --encrypted-regex --help --in-place --input-type --json --key --output-type --quiet --rm-age --rm-vault-transit --save --unencrypted-regex --value --value-stdin --vault-transit --version --yes -h -i -q -V -y"
    case "$prev" in
        --input-type|--output-type)
            mapfile -t COMPREPLY < <(compgen -W "yaml json toml binary" -- "$cur")
            return ;;
        --config)
            mapfile -t COMPREPLY < <(compgen -f -- "$cur")
            return ;;
        --age|--vault-transit|--add-age|--rm-age|--add-vault-transit|--rm-vault-transit|--encrypted-regex|--unencrypted-regex|--key|--value)
            return ;;
    esac
    if [[ "$cur" == -* ]]; then
        mapfile -t COMPREPLY < <(compgen -W "$options" -- "$cur")
        return
    fi
    local word
    for word in "${COMP_WORDS[@]:1:COMP_CWORD-1}"; do
        case "$word" in
            decrypt|edit|encrypt|keygen|recipients|set|unset|updatekeys)
                mapfile -t COMPREPLY < <(compgen -f -- "$cur")
                return ;;
        esac
    done
    mapfile -t COMPREPLY < <(compgen -W "$commands" -- "$cur")
}
complete -o filenames -F _sops_mini sops-mini
