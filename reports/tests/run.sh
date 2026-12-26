#!/usr/bin/env bash
# Checks every rule of the receiver against a real server on this machine. Needs Linux, PHP 8.1 or newer and curl:
#   bash reports/tests/run.sh
# Every group gets a server and a folder of its own, so that the limits of one cannot hide a mistake in another.
# PAGES=<folder> also saves the pages, so that somebody can look at them.
set -u
here=$(cd "$(dirname "$0")" && pwd)
code=$(dirname "$here")
temp=$(mktemp -d)
out=$temp/out head=$temp/head sent=$temp/sent.json jar=
passed=0 failed=0 groups=0 server= github= status=
password='correct horse battery'
hash=$(php -r 'echo password_hash($argv[1], PASSWORD_BCRYPT, ["cost" => 4]);' -- "$password")

stop() {
  [ -n "$server" ] && kill -- "-$server" 2>/dev/null
  server=
}
trap 'stop; [ -n "$github" ] && kill -- "-$github" 2>/dev/null; rm -rf "$temp"' EXIT

config() { # the data folder, the hash, more lines
  printf "<?php return ['data' => '%s', 'password' => '%s', 'public_per_sender' => 1000, %s];" "$1" "$2" "${3-}" > "$site/reports/config.php"
}

fresh() { # what stands in config.php besides the folder and the password
  stop
  groups=$((groups + 1))
  root=$temp/$groups site=$temp/$groups/site data=$temp/$groups/kept jar=
  mkdir -p "$site/reports"
  cp "$code"/{apps,send,inbox,shared,github}.php "$site/reports/"
  config "$data" "$hash" "${1-}"
  local port=$((20000 + RANDOM % 20000))
  url=http://127.0.0.1:$port/reports
  # Otherwise a change to config.php would only count two seconds later.
  PHP_CLI_SERVER_WORKERS=6 setsid php -d opcache.enable=0 -S "127.0.0.1:$port" -t "$site" > "$root/log" 2>&1 &
  server=$!
  for _ in {1..50}; do
    curl -s -o /dev/null "http://127.0.0.1:$port/" && return
    sleep 0.1
  done
  echo "the server did not start"; cat "$root/log"; exit 1
}

check() { # what should be true, and the command that finds out
  local name=$1
  shift
  if "$@"; then
    passed=$((passed + 1)); echo "ok    $name"
  else
    failed=$((failed + 1)); echo "FAIL  $name"
    echo "      command: ${*:0:9}" | head -c 300; echo; echo "      status: $status"; head -c 500 "$out" | sed 's/^/      /'; echo
  fi
}
not() { ! "$@"; }
is() { [ "$status" = "$1" ]; }
says() { grep -qF -- "$1" "$out"; }
header() { grep -qi -- "^$1" "$head"; }
count() { [ "$(ls "$data/$1" 2>/dev/null | wc -l)" = "$2" ]; }
same() { [ "$1" = "$2" ] || { echo "      $1 is not $2"; false; }; }

post() { # the file to send, more for curl
  local file=$1
  shift
  status=$(curl -s -o "$out" -D "$head" -w '%{http_code}' -H "Content-Type: ${type-application/json}" -H 'Expect:' "$@" --data-binary "@$file" "$url/send.php")
}
get() { # the address after the folder, more for curl
  local address=$1
  shift
  status=$(curl -s -g -o "$out" -D "$head" -w '%{http_code}' -b "$jar" "$@" "$url/$address")
}
form() { # name=value for every field
  local fields=()
  for f in "$@"; do fields+=(--data-urlencode "$f"); done
  status=$(curl -s -o "$out" -D "$head" -w '%{http_code}' -b "$jar" "${extra[@]}" "${fields[@]}" "$url/inbox.php")
}
extra=()
sign_in() { jar=; form do=signin "password=${1-$password}"; jar=$(sed -n 's/^Set-Cookie: \(__Host-inbox=[^;]*\).*/\1/Ip' "$head" | tail -1); }
token() { get inbox.php; sed -n 's/.*name="token" value="\([0-9a-f]*\)".*/\1/p' "$out" | head -1; }
# What every answer says to the browser, once and not twice.
SAFE=(
  'Strict-Transport-Security: max-age=63072000' 'X-Frame-Options: DENY' 'X-Content-Type-Options: nosniff' 'Referrer-Policy: no-referrer'
  'Permissions-Policy: .*camera=()' 'Cross-Origin-Opener-Policy: same-origin' 'Cross-Origin-Embedder-Policy: require-corp'
  'Cross-Origin-Resource-Policy: same-origin' "Content-Security-Policy: default-src 'none'" 'X-Robots-Tag: noindex'
)
safe() { # what answered
  local line
  for line in "${SAFE[@]}"; do check "$1 says ${line%%:*} once" same "$(grep -ci -- "^$line" "$head") of $(grep -ci -- "^${line%%:*}:" "$head")" '1 of 1'; done
  check "$1 does not say what it is made with" not header X-Powered-By
}
newest() { ls "$data/${1-inbox}" | sort -r | head -1; }

letter() { # title, text, rest, contact, picture as a file
  php -r '
    [, $to, $title, $text, $rest, $contact, $picture] = $argv + array_fill(0, 7, "");
    $sent = ["title" => $title, "text" => $text, "rest" => $rest] + ($contact === "" ? [] : ["contact" => $contact]) + (getenv("PRIVATE") ? [] : ["public" => true]) + (getenv("APP") ? ["app" => getenv("APP")] : []);
    file_put_contents($to, json_encode($sent + ($picture === "" ? [] : ["picture" => base64_encode(file_get_contents($picture))])));
  ' -- "$sent" "$@"
}
raw() { printf '%s' "$1" > "$sent"; }

app=$here/from-app.json
php -r 'file_put_contents($argv[2], base64_decode(json_decode(file_get_contents($argv[1]), true)["picture"]));' -- "$app" "$temp/good.png"

echo "== the files themselves"
lint() { php -l "$1" > "$out" 2>&1; }
for file in "$code"/*.php; do check "PHP can read $(basename "$file")" lint "$file"; done
[ "$failed" = 0 ] || exit 1
senders=$(php -r '
  chdir($argv[1]); require "shared.php";
  $of = function (string $address): string { $_SERVER["REMOTE_ADDR"] = $address; return sender("salt"); };
  echo $of("1.2.3.4") === $of("::ffff:1.2.3.4") ? 1 : 0, $of("1.2.3.4") !== $of("::ffff:1.2.3.5") ? 1 : 0,
    $of("2001:db8:1:2::1") === $of("2001:db8:1:ff03:9::") ? 1 : 0, $of("2001:db8:1:2::1") !== $of("2001:db8:2:2::1") ? 1 : 0;
' -- "$code")
check "a sender stays the same one with another address of the same line" same "$senders" 1111

echo "== what is taken and what is not"
fresh "'per_hour' => 1000"
for method in GET PUT DELETE OPTIONS HEAD; do
  status=$(curl -s -o "$out" -D "$head" -w '%{http_code}' $([ $method = HEAD ] && echo -I || echo -X $method) "$url/send.php")
  check "$method is refused" is 405
done
check "it says that only POST works" header 'Allow: POST'
safe "a refusal"
for type in text/plain multipart/form-data application/x-www-form-urlencoded application/jsonx ''; do
  post "$app"; check "the type «$type» is refused" is 415
done
unset type
for wrong in '' '{' '[]' '["a"]' '7' '"text"' 'null' '{}' '{"title":"a"}' '{"text":""}' '{"text":" \n "}' '{"text":["a"]}' '{"text":{"a":"b"}}' '{"text":7}' '{"text":"a","title":null,"more":"b"}' '{"text":"a","contact":["b"]}' '{"text":"a","picture":7}' $'{"text":"\xff"}'; do
  raw "$wrong"; post "$sent"; check "refused: $(printf '%q' "$wrong")" is 400
done
for field in title text rest contact; do
  php -r 'file_put_contents($argv[1], json_encode([$argv[2] => str_repeat("a", 50001)] + ["text" => "a"]));' -- "$sent" $field
  post "$sent"; check "far too much in «$field» is refused" is 413
done
for size in 6291457 7500000; do
  head -c $size /dev/zero | tr '\0' ' ' > "$sent"; post "$sent"; check "$size bytes are refused" is 413
done
check "an error is one fixed word" same "$(cat "$out")" '{"error":"tooLarge"}'
curl -s -m 5 -o "$out" -w '%{http_code}' -H 'Content-Type: application/json' -H 'Expect:' -H 'Content-Length: 5' --data-binary "@$app" "$url/send.php" > /dev/null
check "a length that lies brings nothing in" count inbox 0

php -r '
  [, $folder] = $argv;
  $good = file_get_contents("$folder/good.png");
  $part = fn (string $type, string $data) => pack("N", strlen($data)) . $type . $data . pack("N", crc32($type . $data));
  $png = fn (int $w, int $h) => "\x89PNG\r\n\x1a\n" . $part("IHDR", pack("NNCCCCC", $w, $h, 8, 6, 0, 0, 0)) . $part("IDAT", gzcompress("\0\0\0\0\0")) . $part("IEND", "");
  $broken = [
    "signature" => substr($good, 0, 8), "head" => substr($good, 0, 33), "cut" => substr($good, 0, -5), "without its end" => substr($good, 0, -12),
    "something behind it" => $good . "<?php echo 1;", "one wrong byte" => substr_replace($good, "x", 45, 1), "too wide" => $png(10001, 1), "too high" => $png(1, 10001),
    "no size" => $png(0, 1), "a length out of this world" => substr_replace($good, "\xff\xff\xff\xff", 33, 4), "gif" => "GIF89a\1\0\1\0\0\0\0;", "page" => "<html><script>alert(1)</script>",
    "gif behind the signature" => "\x89PNG\r\n\x1a\nGIF89a", "nothing" => "",
  ];
  mkdir("$folder/broken");
  foreach ($broken as $name => $file) file_put_contents("$folder/broken/$name", $file);
  file_put_contents("$folder/large.png", $png(10000, 10000));
' -- "$temp"
for picture in "$temp"/broken/*; do
  letter a a '' '' "$picture"; post "$sent"; check "no picture: $(basename "$picture")" is 400
done
raw '{"text":"a","picture":"not base64!"}'; post "$sent"; check "no picture: no Base64" is 400
check "nothing of all that was kept" count inbox 0
check "and nothing is half there" count coming 0

before=$(find "$root" -path "$data" -prune -o -type f -not -name log -print | sort | xargs md5sum)
post "$app"
check "what Janitor sends is taken" is 200
check "the answer is the number and nothing else" same "$(cat "$out")" '{"number":"1"}'
check "it is JSON" header 'Content-Type: application/json'
check "it is not for other pages" not header 'Access-Control'
check "it is not kept on the way" header 'Cache-Control: no-store'
safe "the answer to a report"
id=$(newest)
check "its folder has a name nobody can guess" grep -qE '^[0-9]{10}-[0-9a-f]{32}$' <<< "$id"
check "only the owner of the server can read it" same "$(stat -c %a "$data" "$data/inbox/$id" "$data/inbox/$id"/* "$data/counts.json" | tr '\n' ' ')" '700 700 600 600 600 '
check "the picture is the same to the last byte" cmp -s "$temp/good.png" "$data/inbox/$id/picture.png"
kept=$(php -r '$a = json_decode(file_get_contents($argv[1]), true); $b = json_decode(file_get_contents($argv[2]), true); unset($a["picture"], $b["number"]); ksort($a); ksort($b); echo $a === $b ? "same" : "other";' -- "$app" "$data/inbox/$id/report.json")
check "the words are the same to the last letter" same "$kept" same
post "$app"
check "sent once more it is still number 1" same "$(cat "$out")" '{"number":"1"}'
check "and still one report" count inbox 1
type='application/json; charset=utf-8'; letter b b; post "$sent"; unset type
check "the next one is number 2" same "$(cat "$out")" '{"number":"2"}'
letter c c '' '' "$temp/large.png"; post "$sent"; check "a picture of 10000 points is fine" is 200
tricks=('../../../../tmp/x' '/etc/passwd' '..\..\x' $'a\nb' 'php://filter/x' 'x.php' '%00' '%2e%2e%2f' '. .' '~root')
for trick in "${tricks[@]}"; do letter "$trick" "$trick" "$trick" "$trick"; post "$sent"; check "a path in every field is only a text: $(printf '%q' "$trick")" is 200; done
check "outside of the data folder nothing changed" same "$(find "$root" -path "$data" -prune -o -type f -not -name log -print | sort | xargs md5sum)" "$before"
check "inside there are only the two files of each report" same "$(find "$data/inbox" -type f -printf '%f\n' | sort -u | tr '\n' ' ')" 'picture.png report.json '
check "the address of the sender is written down nowhere" not grep -rqF 127.0.0.1 "$data"

echo "== limits"
fresh "'per_hour' => 3"
for i in 1 2 3; do letter "$i" "$i"; post "$sent"; done
check "three in an hour" is 200
letter 4 4; post "$sent"
check "not a fourth" is 429
check "it was not kept" count inbox 3
post "$sent" -H 'X-Forwarded-For: 9.9.9.9' -H 'Client-Ip: 9.9.9.9'
check "a made up address does not help" is 429
post "$sent" --interface 127.0.0.2
check "somebody else still can" is 200
php -r '$c = json_decode(file_get_contents($argv[1]), true); foreach ($c["senders"] as &$s) $s = array_map(fn ($at) => $at - 3601, $s); file_put_contents($argv[1], json_encode($c));' -- "$data/counts.json"
letter 5 5; post "$sent"; check "an hour later it goes on" is 200
old=$(cat "$data/counts.json")
php -r '$c = json_decode(file_get_contents($argv[1]), true); $c["day"] = "2026-01-01"; file_put_contents($argv[1], json_encode($c));' -- "$data/counts.json"
letter 6 6; post "$sent"
check "the numbers go on the next day" same "$(cat "$out")" '{"number":"6"}'
day=$(php -r '$a = json_decode($argv[1], true); $b = json_decode(file_get_contents($argv[2]), true); echo $a["salt"] !== $b["salt"] ? 1 : 0, array_intersect_key($a["senders"], $b["senders"]) ? 0 : 1, count($b["senders"]);' -- "$old" "$data/counts.json")
check "the next day has another salt and has forgotten all senders" same "$day" 111

fresh "'per_day' => 2"
for i in 1 2 3; do letter "$i" "$i"; post "$sent" --interface "127.0.0.$i"; done
check "after the limit of the day nobody gets in" is 429
check "two were kept" count inbox 2

fresh "'megabytes' => 0.01"
letter 1 "$(head -c 6000 /dev/zero | tr '\0' a)"; post "$sent"; check "there is room" is 200
letter 2 "$(head -c 6000 /dev/zero | tr '\0' a)"; post "$sent"; check "the inbox is full" is 507
check "the full one was not kept" count inbox 1

fresh "'megabytes' => 1"
php -r '
  $part = fn (string $type, string $data) => pack("N", strlen($data)) . $type . $data . pack("N", crc32($type . $data));
  file_put_contents($argv[1], "\x89PNG\r\n\x1a\n" . $part("IHDR", pack("NNCCCCC", 1, 1, 8, 6, 0, 0, 0)) . $part("tEXt", str_repeat("a", 300000)) . $part("IDAT", gzcompress("\0\0\0\0\0")) . $part("IEND", ""));
' -- "$temp/heavy.png"
letter 1 'With room' '' '' "$temp/heavy.png"; post "$sent"; check "a heavy picture is kept while there is room" test -f "$data/inbox/$(newest)/picture.png"
sleep 1; letter 2 'Without room' '' '' "$temp/heavy.png"; post "$sent"; check "once half is used only the words are kept" is 200
check "the picture of that one is not there" test ! -e "$data/inbox/$(newest)/picture.png"
sign_in; get "inbox.php?id=$(newest)"; check "and the inbox says that there was one" says 'no room for its picture'
sleep 1; letter 3 'Never had one'; post "$sent"; get "inbox.php?id=$(newest)"; check "but not of one that never had any" not says 'no room for its picture'

fresh "'per_hour' => 5"
for i in {1..12}; do letter "$i" "at once $i"; cp "$sent" "$temp/at-once-$i"; done
for i in {1..12}; do curl -s -w ' %{http_code}\n' -H 'Content-Type: application/json' --data-binary "@$temp/at-once-$i" "$url/send.php" > "$temp/answer-$i" & at[$i]=$!; done
wait "${at[@]}"
check "of twelve at once five get in" same "$(cat "$temp"/answer-* | grep -c ' 200$')" 5
check "and seven do not" same "$(cat "$temp"/answer-* | grep -c ' 429$')" 7
check "each has a number of its own" same "$(cat "$temp"/answer-* | grep ' 200$' | sort | tr -d '\n')" '{"number":"1"} 200{"number":"2"} 200{"number":"3"} 200{"number":"4"} 200{"number":"5"} 200'
check "five are there" count inbox 5
check "really more than one worked on them" test "$(grep -o '^\[[0-9]*\]' "$root/log" | sort -u | wc -l)" -ge 3
flock "$data/tries.lock" sleep 2 &
sleep 0.3; from=$(date +%s%N); letter tries tries; post "$sent"
check "wrong passwords do not hold up a report" test $((($(date +%s%N) - from) / 1000000)) -le 1000
flock "$data/lock" sleep 2 &
sleep 0.3; from=$(date +%s%N); letter wait wait; post "$sent"
check "nobody counts while another one does" test $((($(date +%s%N) - from) / 1000000)) -ge 1200

echo "== the data folder"
fresh
for folder in "$site/kept" "$site" "$site/reports/kept" "$root/none/../site/kept" "$root/site/reports/../kept" reports ''; do
  config "$folder" "$hash"
  post "$app"; check "refused as a data folder: «${folder#"$root"}»" is 503
done
check "nothing was even made there" same "$(find "$site" -mindepth 2 | sort | xargs -n1 basename | tr '\n' ' ')" 'apps.php config.php github.php inbox.php send.php shared.php '
ln -s "$site" "$root/link"; config "$root/link" "$hash"; post "$app"; check "refused: a link that leads into the pages" is 503
config "$root/link/kept" "$hash"; post "$app"; check "refused: a folder behind such a link" is 503
mkdir -p "$root/public_html/kept"; config "$root/public_html/kept" "$hash"; post "$app"; check "refused: the pages of another domain" is 503
config "$root/not/there" "$hash"; post "$app"; check "refused: a place that does not exist" is 503
get inbox.php; check "the inbox says why" says 'where a browser can open it'
check "but not where" not says "$root"
rm "$site/reports/config.php"; post "$app"; check "without config.php nothing is taken" is 503
get inbox.php; check "and the inbox says that" says 'no config.php yet'

echo "== the first password"
config "$data" ''
post "$app"; check "nothing is taken before somebody can read it" is 503
get inbox.php; check "the inbox asks for a password" says 'Choose a password'
[ -n "${PAGES-}" ] && mkdir -p "$PAGES" && cp "$out" "$PAGES/choose.html" && cp "$head" "$PAGES/choose.head"
form password=short again=short; check "a short one makes no line" not says '$2y$'
form "password=$password" again=other; check "two different ones make no line" not says '$2y$'
before=$(find "$site" "$data" -type f | sort | xargs md5sum)
form "password=$password" "again=$password"
line=$(sed -n 's/.*\($2y$[^&]*\)&#039;,<.*/\1/p' "$out")
check "the line fits the password" php -r 'exit(password_verify($argv[1], $argv[2]) ? 0 : 1);' -- "$password" "$line"
check "the page does not repeat the password" not says "$password"
check "a stranger has changed nothing with that" same "$(find "$site" "$data" -type f | sort | xargs md5sum)" "$before"
sign_in; check "and cannot sign in" same "$jar" ''
config "$data" "$password"; get inbox.php; check "a password in plain words does not count" says 'Choose a password'
config "$data" "$line"; sign_in; check "with the line in config.php the owner can" test -n "$jar"

echo "== the inbox for strangers"
fresh
letter 'Secret title' 'Secret words' 'Secret details' 'secret@example.org' "$temp/good.png"; post "$sent"; id=$(newest)
for address in inbox.php "inbox.php?id=$id" "inbox.php?picture=$id" 'inbox.php?box=archive' "inbox.php/$id" 'inbox.php?do=signin'; do
  get "$address"; check "a stranger sees nothing: ${address/$id/<id>}" not grep -qi -e secret -e PNG "$out"
done
check "only the way in" says 'type="password"'
for h in "Content-Security-Policy: default-src 'none'; img-src 'self'; style-src 'nonce-" 'Cache-Control: .*no-store'; do check "it says $h" header "$h"; done
safe "the way in"
check "a stranger gets no cookie" not header Set-Cookie
check "the style has the mark of the header" same "$(sed -n 's/.*nonce="\([^"]*\)".*/\1/p' "$out")" "$(sed -n "s/.*'nonce-\([^']*\)'.*/\1/Ip" "$head")"
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/signin.html" && cp "$head" "$PAGES/signin.head"
for do in done delete back signout; do form "do=$do" "id=$id" token=; check "a stranger cannot do «$do»" count inbox 1; done
jar=__Host-inbox=$(printf '0%.0s' {1..64}); get inbox.php; check "a made up session is none" says 'type="password"'
jar='__Host-inbox=../counts.json'; get inbox.php; check "nor is a path" says 'type="password"'
check "strangers leave no sessions behind" count sessions 0
get inbox.php -H 'Host: example.org'; check "over an open line there is no field for a password" is 403
check "and really none" not says 'type="password"'
get inbox.php -H 'Host: example.org' -H 'X-Forwarded-Proto: https'; check "over an encrypted one there is" says 'type="password"'
for i in 1 2 3; do sign_in "wrong $i"; check "wrong password $i" is 403; done
check "it leads to no session" count sessions 0
sign_in; check "then even the right one has to wait" is 429
sign_in; check "and stays outside" same "$jar" ''
extra=(--interface 127.0.0.2); sign_in; extra=(); check "somebody else does not have to wait" test -n "$jar"
later() { php -r '$c = json_decode(file_get_contents($argv[1]), true); foreach ($c["tries"] as &$t) $t["until"] -= $argv[2]; file_put_contents($argv[1], json_encode($c));' -- "$data/tries.json" "$1"; }
later 31; sign_in 'wrong 4'; check "after half a minute there is one more try" says 'not the password'
later 31; sign_in; check "after that one it takes longer" is 429
later 30; sign_in; check "but it ends" test -n "$jar"
check "whoever gets in starts at zero again" same "$(php -r 'echo count(json_decode(file_get_contents($argv[1]), true)["tries"]);' -- "$data/tries.json")" 0
check "it says nowhere who tried" not grep -rqF 127.0.0 "$data"
php -r '$c = json_decode(file_get_contents($argv[1]), true); for ($i = 0; $i < 30000; $i++) $c["tries"][hash("sha256", "$i")] = ["tries" => 1, "until" => time() - ($i < 15000 ? 3601 : 0)]; file_put_contents($argv[1], json_encode($c));' -- "$data/tries.json"
sign_in wrong; check "many strangers do not lock the owner out" is 403
check "the list of tries stays small" test "$(php -r 'echo count(json_decode(file_get_contents($argv[1]), true)["tries"]);' -- "$data/tries.json")" -le 10000
rm "$data/tries.json"
for i in {1..12}; do printf 'do=signin&password=wrong' | curl -s -o /dev/null -w '%{http_code}\n' --data-binary @- "$url/inbox.php" > "$temp/try-$i" & at[$i]=$!; done
wait "${at[@]}"
check "of twelve tries at once three are looked at" same "$(cat "$temp"/try-* | grep -c 403)" 3

echo "== the inbox for its owner"
fresh "'per_hour' => 1000"
sign_in
form do=signin "password=$password"; check "signing in twice does no harm" is 303
sign_in
for flag in path=/ secure HttpOnly SameSite=Lax; do check "the cookie is $flag" grep -qi "^Set-Cookie: __Host-inbox=.*; $flag" "$head"; done
check "after signing in it leads to the inbox" header 'Location: inbox.php'
check "it is for this address alone" not grep -qi '^Set-Cookie:.*domain=' "$head"
check "nobody can sign in with what lies in the folder" not grep -rqF "${jar#*=}" "$data"
check "and not with its name" not test -e "$data/sessions/${jar#*=}"
kept=$jar; jar=__Host-inbox=$(ls "$data/sessions" | head -1); get inbox.php; check "not even as a cookie" says 'type="password"'; jar=$kept
check "PHP never reads objects out of a file" not grep -nE 'session_start|unserialize' "$code"/*.php
get inbox.php; check "nothing there yet" says 'Nothing here.'
post "$app"; id=$(newest)
get "inbox.php?id=$id"
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/report.html" && cp "$head" "$PAGES/report.head" && cp "$temp/good.png" "$PAGES/"
check "the words are there" says 'Die Liste bleibt leer.'
check "the details are there" says 'Windows 11 25H2 (26300.1)'
check "the contact is there" says 'somebody@example.org'
check "it says that there is no bot yet" says 'as soon as there is <a href="inbox.php?github">a bot</a>'
check "and nothing invites to make a second issue" not says 'issues/new'
mark() { php -r '$r = json_decode(file_get_contents($argv[1]), true); $r["issue"] = $argv[2]; file_put_contents($argv[1], json_encode($r));' -- "$data/inbox/$1/report.json" "$2"; }
mark "$id" 'javascript:alert(1)'; get "inbox.php?id=$id"; check "only what looks like GitHub becomes a link" not says 'javascript:'
mark "$id" refused; get "inbox.php?id=$id"; check "what GitHub did not take from the bot can be written by hand" says 'Write the issue yourself'
address=$(php -r 'preg_match("~href=\"(https://github[^\"]+)~", file_get_contents($argv[1]), $m); echo html_entity_decode($m[1], ENT_QUOTES);' -- "$out")
check "the address for GitHub is the one Janitor would have opened" same "$address" "$(cat "$here/issue.txt")"
check "the contact is not in it" not grep -qiE 'somebody|example\.org' <(php -r 'echo rawurldecode(rawurldecode($argv[1]));' -- "$address")
check "it opens in a new tab and says nothing about where it came from" says 'target="_blank" rel="noopener noreferrer" href="https://github.com/AbbadonTRD/Janitor/issues/new?title='
get "inbox.php?picture=$id"
check "the picture arrives as it was" cmp -s "$out" "$temp/good.png"
for h in 'Content-Type: image/png' 'X-Content-Type-Options: nosniff' "Content-Security-Policy: default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"; do check "the picture says $h" header "$h"; done
safe "the picture"

evil='<script>alert(1)</script>"'"'"'><img src=x onerror=alert(2)><!--</pre></textarea></title>'
letter "$evil" "$evil" "$evil" "$evil"; post "$sent"; bad=$(ls -t "$data/inbox" | head -1)
for address in inbox.php "inbox.php?id=$bad"; do
  get "$address"
  check "HTML in every field stays a text: ${address/$bad/<id>}" says '&lt;script&gt;alert(1)&lt;/script&gt;&quot;&#039;&gt;&lt;img src=x'
  check "nothing of it is alive: ${address/$bad/<id>}" not grep -qE '<script|<img src=x|<!--|</textarea' "$out"
done
check "all four fields and the title of the page were shown" test "$(grep -o '&lt;script&gt;' "$out" | wc -l)" -ge 5
for trick in "../inbox/$id" "$id/../$id" "../../../../../../etc/passwd" "$id%00" "$id%0a" "$id/report.json" x 0; do
  get "inbox.php?id=$trick"; check "a path is no report: ${trick//$id/<id>}" is 404
  get "inbox.php?picture=$trick"; check "a path is no picture: ${trick//$id/<id>}" is 404
done
get "inbox.php?id[]=$id"; check "a list is no report" says '<h1>Inbox</h1>'

token=$(token)
for do in done back delete signout; do
  form "do=$do" "id=$id"; check "«$do» without the token does nothing" is 403
  form "do=$do" "id=$id" "token=${token/[0-9]/x}"; check "«$do» with a wrong one neither" is 403
  extra=(-H 'Sec-Fetch-Site: cross-site'); form "do=$do" "id=$id" "token=$token"; extra=(); check "«$do» from another page neither" is 403
  get "inbox.php?do=$do&id=$id&token=$token"; check "«$do» as a link neither" test -d "$data/inbox/$id"
done
for trick in '..' '../../site/reports' "../inbox/$id" ''; do form do=delete "id=$trick" "token=$token"; check "a path cannot be deleted: ${trick//$id/<id>}" is 404; done
check "everything is still there" test -f "$site/reports/send.php" -a -f "$data/inbox/$id/report.json"
form do=done "id=$id" "token=$token"; check "Done puts it into the archive" test -f "$data/archive/$id/report.json" -a ! -e "$data/inbox/$id"
get 'inbox.php?box=archive'; check "there it can be found" says "$id"
get inbox.php; check "in the inbox it cannot" not says "$id"
form do=back "id=$id" "token=$token"; check "and back again" test -f "$data/inbox/$id/picture.png"
get "inbox.php?id=$id"; check "deleting takes a second click" says '<details><summary>Delete</summary><form'
form do=delete "id=$id" "token=$token"; check "then it is gone with its picture" test ! -e "$data/inbox/$id" -a ! -e "$data/archive/$id"
get "inbox.php?id=$id"; check "and says so" is 404

letter old old '' '' "$temp/good.png"; post "$sent"; id=$(ls -t "$data/inbox" | head -1)
plant() { cp -r "$data/inbox/$id" "$data/$1/$(($(date +%s) - $2 * 86400 - 60))-$(printf '%032d' "$2")"; }
plant inbox 180; plant archive 180; plant inbox 179; plant archive 179; plant coming 1
get inbox.php
check "after 180 days it is gone, after 179 it is not" same "$(ls "$data/inbox" "$data/archive" | grep -oE '0{20,}[0-9]+$' | tr '\n' ' ')" "$(printf '%032d %032d ' 179 179)"
check "what was never finished goes after a day" count coming 0
plant archive 180; letter new new; post "$sent"; check "a new report clears up as well" same "$(ls "$data/archive" | grep -c '180$')" 0
get inbox.php
order=$(grep -oE 'id=[0-9]{10}' "$out" | cut -c4-)
check "the newest stands on top" same "$order" "$(sort -r <<< "$order")"
check "and there are several" test "$(wc -l <<< "$order")" -ge 4
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/list.html" && cp "$head" "$PAGES/list.head"

config "$data" "$(php -r 'echo password_hash("another password", PASSWORD_BCRYPT);')"; get inbox.php; check "a new password ends the old session" says 'type="password"'
config "$data" "$hash"; rm "$data"/sessions/*; sign_in; token=$(token)
form do=signout "token=$token"; get inbox.php; check "signed out is signed out" says 'type="password"'
check "and nothing of it is left" count sessions 0
sign_in; sed -i -E 's/"until":[0-9]+/"until":1700000000/' "$data"/sessions/*; get inbox.php; check "after half a day the password is asked again" says 'type="password"'
rm "$data"/sessions/*; echo '{"until":1}' > "$data/sessions/old"; touch -d '2 days ago' "$data/sessions/old"; sign_in; check "old ones are thrown away" count sessions 1
echo 'O:8:"stdClass":0:{}' > "$data/sessions/$(ls "$data/sessions")"; get inbox.php; check "a broken one is none" says 'type="password"'
sign_in; mv "$data/inbox" "$data/away"; touch "$data/inbox"; get inbox.php; check "when the storage is broken no path is told" not says "$root"
letter x x; post "$sent"; check "and Janitor hears that it did not work" test "$status" -ge 500

echo "== which app it came from"
fresh "'per_hour' => 1000"
raw '{"text":"From a Janitor that does not say so"}'; post "$sent"; check "an app that does not say who it is counts as the first one" says '"number"'
for app in janitor viebbook jfp-1; do APP=$app letter a "From $app"; post "$sent"; check "$app is known" is 200; done
for wrong in '"other"' '"Janitor"' '"AbbadonTRD/Janitor"' '""' '"../x"' 1 '["janitor"]' true; do raw "{\"text\":\"a\",\"app\":$wrong}"; post "$sent"; check "nobody can send from the app $wrong" is 400; done
check "only those four are there" count inbox 4
sign_in; get inbox.php
for name in Janitor viebBook JFP-1; do check "the inbox says that one is from $name" says "from $name"; done
old=$(newest); php -r '$r = json_decode(file_get_contents($argv[1]), true); unset($r["app"]); file_put_contents($argv[1], json_encode($r));' -- "$data/inbox/$old/report.json"
get "inbox.php?id=$old"; check "a report from before there were several apps can still be read" says 'from Janitor'
list=$(php -r 'foreach (require $argv[1] as $key => $app) { echo "$key $app[name] $app[repo]\n"; }' -- "$code/apps.php")
check "every app has its own repository" same "$list" $'janitor Janitor AbbadonTRD/Janitor\nviebbook viebBook AbbadonTRD/viebBook-Updater-W11\njfp-1 JFP-1 AbbadonTRD/JFP-1'
for bad in "[]" "['A b' => ['name' => 'x', 'repo' => 'me/x']]" "['x' => ['name' => '', 'repo' => 'me/x']]" "['x' => ['name' => 'x', 'repo' => 'https://github.com/me/x']]" "['x' => ['name' => 'x', 'repo' => 'me/../x']]" "['x' => 'me/x']"; do
  config "$data" "$hash" "'apps' => $bad"; get inbox.php; check "a list like $bad is not used" says 'apps.php'
done

echo "== one sender cannot fill the public list"
fresh "'per_hour' => 1000, 'public_per_sender' => 3"
held() { grep -l '"held":true' "$data"/inbox/*/report.json 2> /dev/null | wc -l; }
for i in 1 2 3; do letter "$i" "Public $i"; post "$sent"; done
check "three public ones go on by themselves" same "$(held)" 0
sleep 1; letter 4 'Public 4'; post "$sent"; id=$(newest); check "the fourth is taken too" is 200
check "but it waits for the owner" same "$(held)" 1
PRIVATE=1 letter 5 'Private 5'; post "$sent"; check "a private one does not count" same "$(held)" 1
letter 6 'Public 6'; post "$sent" --interface 127.0.0.2; check "somebody else has three of their own" same "$(held)" 1
get "inbox.php?id=$id"; check "a stranger cannot let it through" says 'type="password"'
form do=let "id=$id" token=x; check "not even with a form" same "$(held)" 1
sign_in; token=$(token); get "inbox.php?id=$id"; check "the inbox says why it waits" says 'sent more than 3 today'
check "and has a button for it" says 'value="let"'
form do=let "id=$id" "token=$token"; check "the owner can let it through" same "$(held)" 0
get "inbox.php?id=$id"; check "then the button is gone" not says 'value="let"'

echo "== issues on GitHub"
fake=$temp/github
mkdir "$fake"; : > "$fake/log"; : > "$fake/issues"
openssl genrsa -traditional -out "$fake/key.pem" 2048 2> /dev/null
key=$(grep -oE '[A-Za-z0-9]{16,}' "$fake/key.pem" | head -1)
mode() { echo "$1" > "$fake/mode"; }
mode ok
port=$((40000 + RANDOM % 10000))
# «hangs up» kills whoever got the request. If that was the first of them, the others go with it, so somebody has to begin anew.
FAKE=$fake PHP_CLI_SERVER_WORKERS=6 setsid bash -c 'while :; do php -S "$0" "$1"; sleep 0.05; done' "127.0.0.1:$port" "$here/fake-github.php" > "$temp/github.log" 2>&1 &
github=$!
github_there() { for _ in {1..50}; do curl -s -o /dev/null "http://127.0.0.1:$port/" && break; sleep 0.1; done; }
github_there
asked() { same "$(grep -c "^$1" "$fake/log")" "$2"; }
issues() { # the page is there before GitHub has answered
  for _ in {1..90}; do [ "$(wc -c < "$fake/issues")" -ge "$1" ] && break; sleep 0.1; done
  sleep 0.2; same "$(wc -c < "$fake/issues")" "$1"
}
last() { php -r '$l = preg_grep("~^POST /repos/me/app/issues ~", file($argv[1])); $r = json_decode(explode(" ", end($l), 3)[2], true); echo json_decode($r["body"], true)[$argv[2]];' -- "$fake/log" "$1"; }
milliseconds() { local from=$(date +%s%N); "$@"; took=$((($(date +%s%N) - from) / 1000000)); }
apps="'apps' => ['first' => ['name' => 'First App', 'repo' => 'me/app'], 'second' => ['name' => 'Second App', 'repo' => 'me/second']]"
to_fake="'github' => 'http://127.0.0.1:$port', $apps, 'per_hour' => 1000"

fresh "$to_fake, 'issues_per_day' => 1000"
PRIVATE=1 letter 'Said privately' 'Only for the maker'; post "$sent"; private=$(newest)
check "a report that was promised to stay private is taken" is 200
letter 'A title' 'Secret words' $'\n\n### Technical details\n```\nJanitor 0.4.0\n```\n' 'somebody@example.org' "$temp/good.png"; post "$sent"
for wrong in '"yes"' 1 null '[]'; do raw "{\"text\":\"a\",\"public\":$wrong}"; [ "$wrong" = null ] || { post "$sent"; check "public can only be yes or no, not $wrong" is 400; }; done
id=$(ls "$data/inbox" | grep -v "$private")
check "without a bot nothing is asked of GitHub" asked '' 0
get 'inbox.php?github'; check "a stranger cannot make one" says 'type="password" name="password"'
get 'inbox.php?code=good-code&state=x'; check "nor slip one in" says 'type="password" name="password"'
sign_in; token=$(token)
get 'inbox.php?github'; check "the owner can" says 'Make the bot on GitHub'
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/connect.html" && cp "$head" "$PAGES/connect.head"
state=$(sed -n 's/.*apps\/new?state=\([0-9a-f]\{64\}\)".*/\1/p' "$out")
check "the way there carries a secret" test -n "$state"
check "this page may send a form to GitHub" grep -qi "^Content-Security-Policy:.*form-action 'self' https://github.com;" "$head"
check "it is the only policy" same "$(grep -ci '^Content-Security-Policy:' "$head")" 1
wish() { php -r 'preg_match("~name=\"manifest\" value=\"([^\"]*)\"~", file_get_contents($argv[1]), $m); $w = json_decode(html_entity_decode($m[1], ENT_QUOTES), true); foreach (array_slice($argv, 2) as $k) { $w = $w[$k]; } echo json_encode($w, JSON_UNESCAPED_SLASHES);' -- "$out" "$@"; }
wished=$(wish name)
check "the bot may only do issues" same "$(wish default_permissions)" '{"issues":"write"}'
check "nobody else can use it" same "$(wish public)" false
check "GitHub does not call back by itself" same "$(wish hook_attributes active)" false
check "GitHub leads back to the inbox" same "$(wish redirect_url)" "\"https://127.0.0.1:${url:17:5}/reports/inbox.php\""
get inbox.php; check "other pages send nothing there" not header "Content-Security-Policy:.*github"

for wrong in '' x "${state/a/b}0"; do get "inbox.php?code=good-code&state=$wrong"; check "no bot with the state «${wrong:0:5}»" is 403; done
for wrong in '' '../x' 'a%2Fb' '%0a'; do get "inbox.php?code=$wrong&state=$state"; check "no bot with the code «$wrong»" is 403; done
check "none of that went to GitHub" asked '' 0
get "inbox.php?code=old-code&state=$state"; check "a code that GitHub does not know" is 502
mode 500; get "inbox.php?code=good-code&state=$state"; check "GitHub is out of order" is 502
check "nothing of that was kept" test ! -e "$data/github.json"

mode 'not installed'; get "inbox.php?code=good-code&state=$state"
check "with the bot it goes on to where it may write" header $'Location: https://github.com/apps/janitor-issue-bot/installations/new\r'
check "only the owner of the server can read the key" same "$(stat -c %a "$data/github.json")" 600
check "the key is not in the page" not says "$key"
get 'inbox.php?github'; check "before that the page leads there again" says 'href="https://github.com/apps/janitor-issue-bot/installations/new"'
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/let-in.html" && cp "$head" "$PAGES/let-in.head"
sleep 0.3; check "and no issue was made" asked 'POST /repos' 0
mode ok; get 'inbox.php?github&installation_id=99&setup_action=install'
check "back from GitHub it says where they go" says 'https://github.com/me/app/issues'
check "and who writes them" says 'Janitor Issue Bot writes them, not you'
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/connected.html" && cp "$head" "$PAGES/connected.head"
check "it never shows the key" not says "$key"
check "the report that waited is an issue now, the private one is not" issues 1
check "it has only its title" same "$(last title)" 'A title'
last body > "$out"
check "it has the words" says 'Secret words'
check "and the details" says 'Janitor 0.4.0'
check "it has the number the person was told" says 'Report 2,'
check "it says that there is a picture" says 'picture'
check "and which app it came from" says 'sent from First App'
check "nobody learns where the inbox is" not says 'inbox'
check "nor that there is a contact" not grep -qiE 'contact|reach|answer|mail' "$out"
check "the contact never goes to GitHub" not grep -q 'somebody@' "$fake/log"
check "nor does the picture" not grep -q "$(base64 -w0 "$temp/good.png" | head -c 40)" "$fake/log"
check "nor anything that was promised to stay private" not grep -q 'Only for the maker\|Said privately' "$fake/log"
get "inbox.php?id=$private"; check "the inbox knows that this one stays private" says 'promised to stay private'
check "and does not offer to break that" not says 'issues/new'
get "inbox.php?id=$id"; check "the inbox leads to the issue" says 'href="https://github.com/me/app/issues/1"'
check "and does not offer a second one" not says 'issues/new'
get "inbox.php?id=$id" -H 'Sec-Fetch-Site: cross-site'; check "a link from elsewhere leads to the report" says 'Secret words'
post "$sent"; get inbox.php
check "a report that is none makes no issue" issues 1

evil=$'```\n@somebody ![x](https://example.org/x.png) <img src=x>\n````\n# Big'
letter "$evil" "$evil" "$evil"; post "$sent"; check "the next report is an issue at once" issues 2
last body > "$out"
check "whatever somebody writes stays a text" same "$(sed -n '1p;2p' "$out" | tr '\n' '|')" '`````text|```|'
check "nothing gets out of that frame" same "$(grep -c '^`````$' "$out")" 2
long=$(printf 'word %.0s' {1..60}); letter long "$long$(printf 'x%.0s' {1..150}) end"; post "$sent"; check "a long line comes through" issues 3
last body > "$out"
check "it is broken at the spaces" same "$(sed -n 2p "$out" | wc -c)" 100
check "nothing of it is lost" same "$(sed -n '/^```text/,/^```$/p' "$out" | grep -v '```' | tr '\n' ' ' | tr -s ' ')" "$long$(printf 'x%.0s' {1..150}) end "
letter "$(printf 'ä%.0s' {1..450})" "$(printf 'ä%.0s' {1..24000})" "$(printf 'ä%.0s' {1..24000})"; post "$sent"; check "a very long one gets through" issues 4
check "not longer than GitHub allows" php -r 'exit(iconv_strlen($argv[1], "UTF-8") <= 256 && iconv_strlen(file_get_contents("php://stdin"), "UTF-8") <= 65536 ? 0 : 1);' -- "$(last title)" < <(last body)
letter long "$(printf 'x%.0s' {1..40000})" "$(printf 'y%.0s' {1..40000})"; post "$sent"; check "even one that is too long for GitHub" issues 5
check "it says where it was cut" same "$(last body | grep -c '^\[shortened\]$')" 2
check "and is not too long any more" test "$(last body | wc -c)" -lt 65536
raw '{"text":"zero \u0000 and \u001b[31m red\r\nnext\tline","title":"zero","public":true}'; post "$sent"; check "signs that nobody can see" issues 6
check "do not go along" same "$(last body | sed -n '2p;3p' | tr '\n\t' '|>')" 'zero  and [31m red|next>line|'
letter '' 'No title at all'; post "$sent"; issues 7 > /dev/null; check "without a title it is called by its number" same "$(last title | tr -d 0-9)" 'Report '

mode slow; letter slow slow; milliseconds post "$sent"
check "a slow GitHub keeps nobody waiting" test "$took" -lt 1500
check "the number is there all the same" says '"number":"'
for _ in {1..12}; do sleep 1; [ "$(wc -c < "$fake/issues")" = 8 ] && break; done
check "and later the issue" issues 8
asked_out() { sleep 0.4; flock "$data/github.lock" true; } # until GitHub has been asked
for wrong in 401 403 404 429 500 'read only' 'not installed' 'no issues' 'bot gone'; do
  mode "$wrong"; letter "$wrong" "$wrong"; post "$sent"; check "GitHub says «$wrong», the report is taken" is 200
  asked_out; get inbox.php; asked_out
done
check "none of them is an issue" issues 8
get inbox.php; check "the inbox says that something is wrong with GitHub" says 'does not know this bot any more'
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/trouble.html" && cp "$head" "$PAGES/trouble.head"
asked_out
for pair in 'read only:may not write issues' 'not installed:may not write in the repository yet' '500:cannot be reached' '401:does not know this bot'; do
  mode "${pair%%:*}"; get 'inbox.php?github'; check "the page says what is wrong: ${pair%%:*}" says "${pair#*:}"
  asked_out
done
mode ok; get inbox.php; check "as soon as it works again all of them get there" issues 17
sleep 0.3; get inbox.php; check "and the inbox is quiet again" not says 'does not know this bot'
so_far() { wc -c < "$fake/issues"; }
called() { basename "$(dirname "$(grep -lF "\"title\":\"$1\"" "$data"/inbox/*/report.json)")"; } # two in the same second have no order
n=$(so_far); mode picky; letter 'refuse me' a; post "$sent"; asked_out; refused=$(called 'refuse me')
letter 'break it' a; post "$sent"; asked_out; letter after after; post "$sent"; get inbox.php
check "one that GitHub refuses does not hold up the others" issues $((n + 1))
mode ok; get inbox.php; asked_out; get inbox.php; asked_out; check "and is not tried for ever" issues $((n + 1))
get "inbox.php?id=$refused"; check "the inbox says which one it was" says 'GitHub did not take it from the bot'
check "and leaves it to the owner" says 'Write the issue yourself'

for how in 'bad gateway' 'hangs up'; do
  n=$(so_far); mode "$how"; letter "$how" once; post "$sent"; asked_out; unclear=$(called "$how")
  mode ok; sleep 0.2; github_there; get inbox.php; asked_out; get 'inbox.php?github'; asked_out
  check "GitHub makes the issue and «$how»: it stays one" issues $((n + 1))
  get "inbox.php?id=$unclear"; check "and the inbox says that nobody knows" says 'it may be an issue or not'
done

n=$(so_far); mode 500; letter first first; post "$sent"; asked_out; sleep 1
before=$(wc -l < "$fake/log"); letter second second; post "$sent"; check "while GitHub is away a report is taken" is 200
asked_out; check "but GitHub is not asked for every one of them" same "$(wc -l < "$fake/log")" "$before"
second=$(called second); mode 'slow issues'; get inbox.php; sleep 0.5
form do=delete "id=$second" "token=$token"; check "one can be deleted while the bot is at work" is 303
sleep 2; asked_out; check "only the other one becomes public" issues $((n + 1))
check "and nothing of it ever went to GitHub" not grep -qF ':\"second\"' "$fake/log"
check "but the other one did" grep -qF ':\"first\"' "$fake/log"

n=$(so_far); mode 500; letter third third; post "$sent"; asked_out; letter fourth fourth; post "$sent"; cp "$data/github.json" "$temp/kept-bot"
mode 'slow issues'; get inbox.php; sleep 0.5; form do=disconnect "token=$token"
sleep 2; asked_out; check "a bot that is disconnected at work stops at once" issues $((n + 1))
check "and its key does not come back" test ! -e "$data/github.json"
cp "$temp/kept-bot" "$data/github.json"; mode ok; get inbox.php; check "with a bot the rest follows" issues $((n + 2)); asked_out

n=$(so_far)
for i in {1..5}; do letter "at once $i" "together $i"; cp "$sent" "$temp/at-once-$i"; done
at=(); for i in {1..5}; do curl -s -o /dev/null -H 'Content-Type: application/json' --data-binary "@$temp/at-once-$i" "$url/send.php" & at[$i]=$!; done
wait "${at[@]}"
check "five at once are five issues" issues $((n + 5)); asked_out
check "each of them once" same "$(grep -o 'at once [1-5]\\"' "$fake/log" | sort | uniq -c | awk '{print $1}' | tr -d '\n')" 11111
check "the key is still whole" php -r 'exit(openssl_pkey_get_private(json_decode(file_get_contents($argv[1]), true)["key"]) ? 0 : 1);' -- "$data/github.json"

n=$(so_far); today=$(php -r 'echo json_decode(file_get_contents($argv[1]), true)["issues"];' -- "$data/counts.json")
check "every issue of today was counted" same "$today" "$((n + 1))" # and the one that nobody knows about
config "$data" "$hash" "$to_fake, 'issues_per_day' => $((today + 2))"
for i in 1 2 3 4; do letter "flood $i" "flood $i"; post "$sent"; done
check "more than allowed in a day are not made public" issues $((n + 2)); asked_out
sleep 0.3; get inbox.php; check "and the inbox says so" says 'wait until tomorrow'
php -r '$c = json_decode(file_get_contents($argv[1]), true); $c["day"] = "2001-01-01"; file_put_contents($argv[1], json_encode($c));' -- "$data/counts.json"
get inbox.php; check "tomorrow the others follow" issues $((n + 4))

config "$data" "$hash" "$to_fake, 'issues_per_day' => 1000"; mode ok; get inbox.php; asked_out; n=$(so_far)
touch "$fake/not-in-second"
APP=second letter 'From the second' 'Second words'; post "$sent"; sleep 0.5; flock "$data/github.lock" true; second=$(newest)
APP=first letter 'From the first' 'First words'; post "$sent"; check "one app where the bot may not write does not hold up the other" issues $((n + 1))
get inbox.php; check "the inbox says which app has the trouble" says 'Second App: The bot may not write in the repository yet'
check "and which app each one is from" says 'from Second App'
check "but only that one" not says 'First App: '
get 'inbox.php?github'; check "the page shows both: the first" says 'First App'
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/two-apps.html" && cp "$head" "$PAGES/two-apps.head"
check "with where it goes" says 'https://github.com/me/app/issues'
check "and the second, which is not let in yet" says 'installations/new'
rm "$fake/not-in-second"; get 'inbox.php?github'; check "once it is let in the report becomes an issue" issues $((n + 2))
check "in the repository of its own app" grep -q '^POST /repos/me/second/issues ' "$fake/log"
check "and nowhere else" same "$(grep '^POST /repos/me/app/issues ' "$fake/log" | grep -c 'Second words')" 0
get "inbox.php?id=$second"; check "the inbox leads there" says "href=\"https://github.com/me/second/issues/$((n + 2))\""
get inbox.php; check "and the trouble is over" not says 'may not write in the repository'
mark "$second" refused; get "inbox.php?id=$second"; check "one that is refused is written by hand in its own repository" says 'href="https://github.com/me/second/issues/new?title='
mark "$second" unclear; get "inbox.php?id=$second"; check "and one that is unclear is looked for there" says 'href="https://github.com/me/second/issues"'
php -r '$r = json_decode(file_get_contents($argv[1]), true); unset($r["issue"]); $r["app"] = "gone"; file_put_contents($argv[1], json_encode($r));' -- "$data/inbox/$second/report.json"
get "inbox.php?id=$second"; check "a report from an app that is not in the list any more stays" says 'not in apps.php any more'
check "and becomes no issue anywhere" issues $((n + 2))
check "the bot has a name GitHub allows" php -r 'exit(strlen(json_decode($argv[1])) <= 34 && str_ends_with(json_decode($argv[1]), " Issue Bot") ? 0 : 1);' -- "$wished"
mode renamed; get 'inbox.php?github'; check "a bot with a new name on GitHub has it here too" says 'My Issue Bot'
mode ok; get 'inbox.php?github'; flock "$data/github.lock" true

get 'inbox.php?github'; check "it can be disconnected" says 'Disconnect'
form do=disconnect; check "not without the token of the page either" is 403
check "the key is written down in one place only" same "$(grep -rlF "$key" "$root" | xargs -n1 basename)" github.json
cp "$data/github.json" "$temp/kept-bot"
form do=disconnect "token=$token"; check "then the key is gone" test ! -e "$data/github.json"
before=$(wc -l < "$fake/log"); letter quiet quiet; post "$sent"; get inbox.php; sleep 0.3
check "and nothing goes to GitHub any more" same "$(wc -l < "$fake/log")" "$before"
config "$data" "$hash" "'github' => 'http://127.0.0.1:1', $apps, 'per_hour' => 1000"
cp "$temp/kept-bot" "$data/github.json"
php -r '$b = json_decode(file_get_contents($argv[1]), true); $b["key"] = "broken"; file_put_contents($argv[1], json_encode($b));' -- "$data/github.json"
get 'inbox.php?github'; check "with a broken key the page still opens" says 'does not know this bot'
check "and the bot can be disconnected" says 'Disconnect</button>'
cp "$temp/kept-bot" "$data/github.json"
letter nobody nobody; milliseconds post "$sent"; check "when nobody answers the report is taken" is 200
check "at once" test "$took" -lt 1500

jar=; get "inbox.php?id=$id"; check "a link to a report asks for the password first" says "name=\"id\" value=\"$id\""
form do=signin "password=$password" "id=$id"; check "and then leads to that report" header "Location: inbox.php?id=$id"
form do=signin "password=$password" 'id=../x'; check "but nowhere else" header $'Location: inbox.php\r'

echo
echo "$passed right, $failed wrong"
[ "$failed" = 0 ] || { echo "--- the server said"; tail -30 "$root/log"; }
[ "$failed" = 0 ]
