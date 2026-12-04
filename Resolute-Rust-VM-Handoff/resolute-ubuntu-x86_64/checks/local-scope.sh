#!/bin/sh
set -e
outer='inherited value'
export shared='from parent'
inner() {
    local outer shared
    [ "$outer" = 'takes two words' ]
    outer=nested
    shared=inner
    [ "$(printenv shared)" = inner ]
}
probe() {
    local outer
    [ "$outer" = 'inherited value' ]
    local outer='takes two words'
    inner
    [ "$outer" = 'takes two words' ]
    [ "$shared" = 'from parent' ]
    local -
    set -f
    case "$-" in *f*) : ;; *) return 1 ;; esac
}
probe
[ "$outer" = 'inherited value' ]
case "$-" in *f*) exit 1 ;; esac
echo local-scope-ok
