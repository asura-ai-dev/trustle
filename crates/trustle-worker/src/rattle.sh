# The worker supplies write_files, seconds and root.
set -eu
trap 'exit 125' HUP INT TERM
package=
if [ -d "$root" ]; then
    cd "$root"
    nonce=$(od -An -N12 -tx1 /dev/urandom | tr -d ' \n')
    [ "${#nonce}" = 24 ]
    package=tests/programs/trustle_job_$nonce
    d="$root/$package"
    mkdir "$d"
else
    # A standalone compiler can check the template but cannot certify it.
    d=$(mktemp -d /tmp/trustle.XXXXXXXXXX)
fi
cleanup() {
    rm -rf "$d"
    # Unique targets never reuse their outputs. Preserve shared library caches.
    if [ -n "$package" ]; then
        rm -rf "$root/bazel-bin/$package"
    fi
}
trap cleanup EXIT
(
    cd "$d"
    mkdir src specs proofs
    write_files
)
if [ -z "$package" ]; then
    cd "$d"
    timeout -k 5 "$seconds" rattle build --crate-name trustle src/lib.rt
    echo TRUSTLE_TEMPLATE_CHECKED
else
    timeout -k 5 "$seconds" bazel build --jobs=2 "//$package:trustle" 2>&1
    for output in theorem tests.theorem typing; do
        test -f "bazel-bin/$package/trustle.$output" || {
            echo "Missing Rattle output: trustle.$output" >&2
            exit 125
        }
    done
    echo TRUSTLE_RATTLE_PROVED
fi
