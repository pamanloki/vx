def "nu-complete vx installed" [] {
    ^xbps-query -l | lines | each { split row -r '\s+' | get 1 | str replace -r '-[^-]+$' '' }
}

def "nu-complete vx repo" [] {
    ^xbps-query -Rs "" | lines | each { split row -r '\s+' | get 1 | str replace -r '-[^-]+$' '' }
}

def "nu-complete vx src" [] { [new edit build clean sum add] }

export extern "vx" [
    ...args: string
    -s -f -i -r -u -c -k -t -l -d -m -x
    --help(-h)
    --version(-V)
]
export extern "vx add" [...pkg: string@"nu-complete vx repo"]
export extern "vx rm" [...pkg: string@"nu-complete vx installed"]
export extern "vx up" []
export extern "vx help" [more?: string]
export extern "vx info" [pkg: string@"nu-complete vx repo"]
export extern "vx ls" [word?: string]
export extern "vx files" [pkg: string@"nu-complete vx repo"]
export extern "vx owns" [path: path]
export extern "vx rdeps" [pkg: string@"nu-complete vx repo"]
export extern "vx log" [date?: string]
export extern "vx clean" []
export extern "vx kernel" []
export extern "vx kernel rm" [...version: string]
export extern "vx mirror" []
export extern "vx src" [action: string@"nu-complete vx src", pkg: string, editor?: string]
