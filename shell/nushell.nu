def "nu-complete vpx installed" [] {
    ^xbps-query -l | lines | each { split row -r '\s+' | get 1 | str replace -r '-[^-]+$' '' }
}

def "nu-complete vpx repo" [] {
    ^xbps-query -Rs "" | lines | each { split row -r '\s+' | get 1 | str replace -r '-[^-]+$' '' }
}

def "nu-complete vpx src" [] { [new edit build clean sum add] }

export extern "vpx" [
    ...args: string
    -s -f -i -r -u -c -k -t -l -d -m -x
    --help(-h)
    --version(-V)
]
export extern "vpx add" [...pkg: string@"nu-complete vpx repo"]
export extern "vpx rm" [...pkg: string@"nu-complete vpx installed"]
export extern "vpx up" []
export extern "vpx help" [more?: string]
export extern "vpx info" [pkg: string@"nu-complete vpx repo"]
export extern "vpx ls" [word?: string]
export extern "vpx files" [pkg: string@"nu-complete vpx repo"]
export extern "vpx owns" [path: path]
export extern "vpx rdeps" [pkg: string@"nu-complete vpx repo"]
export extern "vpx log" [date?: string]
export extern "vpx clean" []
export extern "vpx kernel" []
export extern "vpx kernel rm" [...version: string]
export extern "vpx mirror" []
export extern "vpx src" [action: string@"nu-complete vpx src", pkg: string, editor?: string]
