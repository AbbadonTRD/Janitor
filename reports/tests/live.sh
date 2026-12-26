#!/usr/bin/env bash
# Looks from outside at a receiver that is really running, and changes nothing there:
#   bash reports/tests/live.sh https://your-domain/reports
# Only this shows what the web server itself adds, answers or gives away. Needs curl.
set -u
place=${1%/}
head=$(mktemp) passed=0 failed=0
trap 'rm -f "$head"' EXIT

check() { # what should be true, and the command that finds out
  local name=$1
  shift
  if "$@"; then passed=$((passed + 1)); else failed=$((failed + 1)); echo "FAIL  $name"; fi
}
lines() { grep -ciE -- "^$1" "$head"; }
one() { [ "$(lines "$1: *$2")" = 1 ] && [ "$(lines "$1:")" = 1 ]; }
not_with() { ! curl -s -o /dev/null -m 20 --tls-max "$1" --tlsv1.0 "$place/send.php"; }
none() { [ "$(lines "$1:")" = 0 ]; }

look() { # what it is, the status it should have, the address, more for curl
  local name=$1 wanted=$2 address=$3 status
  shift 3
  status=$(curl -s -o /dev/null -D "$head" -w '%{http_code}' -m 20 "$@" "$address")
  echo "$status  $name"
  check "$name: $status is not $wanted" grep -qE "^($wanted)$" <<< "$status"
  check "$name: HSTS" one Strict-Transport-Security 'max-age=63072000'
  check "$name: no frames" one X-Frame-Options DENY
  check "$name: no guessing of types" one X-Content-Type-Options nosniff
  check "$name: no referrer" one Referrer-Policy no-referrer
  check "$name: no camera and the like" one Permissions-Policy '.*camera=\(\)'
  for policy in Opener:same-origin Embedder:require-corp Resource:same-origin; do
    check "$name: Cross-Origin-${policy%:*}-Policy" one "Cross-Origin-${policy%:*}-Policy" "${policy#*:}"
  done
  # The hosting may add one of its own. Both count then, so a second one only makes it stricter.
  check "$name: nothing is loaded from anywhere" test "$(lines "Content-Security-Policy: *default-src 'none'")" = 1
  check "$name: not what it is made with" none X-Powered-By
  check "$name: no cookie for a stranger" none Set-Cookie
}

look 'the folder' 200 "$place/"
look 'the inbox' 200 "$place/inbox.php"
look 'a report that is not there' 200 "$place/inbox.php?id=1700000000-0123456789abcdef0123456789abcdef"
look 'a wrong form' 403 "$place/inbox.php" -H 'Sec-Fetch-Site: cross-site' -d do=signin
look 'the receiver, opened' 405 "$place/send.php"
look 'the receiver, sent something else' 415 "$place/send.php" -H 'Content-Type: text/plain' -d x
look 'the receiver, sent nothing' 400 "$place/send.php" -H 'Content-Type: application/json' -d '{}'
for file in config.php config.example.php shared.php github.php apps.php README.md config.php.bak config.php~ .user.ini tests/run.sh; do
  look "$file" '403|404' "$place/$file"
done
look 'something that is not there' '404' "$place/nothing"
# Some web servers refuse these before any rule of ours counts, so only that they do.
for file in .htaccess .git/config; do
  status=$(curl -s -o /dev/null -w '%{http_code}' -m 20 "$place/$file")
  echo "$status  $file"
  check "$file: $status is not closed" grep -qE '^40[34]$' <<< "$status"
done
# PHP writes its complaints there on some hostings, with paths and all.
look 'the log of PHP' '403|404' "$place/error_log"
case $place in https://*)
  status=$(curl -s -o /dev/null -w '%{http_code} %{redirect_url}' -m 20 "http://${place#https://}/inbox.php")
  check "http leads to https: $status" test "$status" = "301 $place/inbox.php"
  for old in 1.0 1.1; do check "TLS $old is off" not_with "$old"; done
esac
echo "$passed right, $failed wrong"
[ "$failed" = 0 ]
