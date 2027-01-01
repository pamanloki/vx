_vpx() {
    local cur=${COMP_WORDS[COMP_CWORD]} words=""
    local cmd=${COMP_WORDS[1]}
    case $cmd in
        -i) cmd=add ;; -r) cmd=rm ;; -f) cmd=info ;; -x) cmd=rdeps ;; -k) cmd=kernel ;; -l) cmd=src ;;
    esac
    case "$COMP_CWORD:$cmd" in
        1:*) words="add rm up help info ls files owns rdeps log clean kernel mirror src" ;;
        *:add|*:i|*:install|*:info|*:files|*:rdeps)
            [[ ${#cur} -ge 2 ]] && words=$(xbps-query -Rs "$cur" | awk '{sub(/-[^-]*$/,"",$2); print $2}') ;;
        *:rm|*:r|*:remove) words=$(xbps-query -l | awk '{sub(/-[^-]*$/,"",$2); print $2}') ;;
        2:src) words="new edit build clean sum add"
               [[ ${COMP_WORDS[1]} == -l ]] && words="new edit build clean checksum install install-nonfree install-custom" ;;
        3:src) [[ -d srcpkgs ]] && words=$(command ls srcpkgs) ;;
        2:kernel) words="rm"
                  [[ ${COMP_WORDS[1]} == -k ]] && words="list remove" ;;
        *:kernel) words=$(vkpurge list 2>/dev/null) ;;
        *:owns) compopt -o default; return ;;
    esac
    mapfile -t COMPREPLY < <(compgen -W "$words" -- "$cur")
}
complete -F _vpx vpx
