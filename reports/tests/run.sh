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
passed=0 failed=0 groups=0 server= status=
password='correct horse battery'
hash=$(php -r 'echo password_hash($argv[1], PASSWORD_BCRYPT, ["cost" => 4]);' -- "$password")

stop() {
  [ -n "$server" ] && kill -- "-$server" 2>/dev/null
  server=
}
trap 'stop; rm -rf "$temp"' EXIT

config() { # the data folder, the hash, more lines
  printf "<?php return ['data' => '%s', 'password' => '%s', %s];" "$1" "$2" "${3-}" > "$site/reports/config.php"
}

fresh() { # what stands in config.php besides the folder and the password
  stop
  groups=$((groups + 1))
  root=$temp/$groups site=$temp/$groups/site data=$temp/$groups/kept jar=
  mkdir -p "$site/reports"
  cp "$code"/{send,inbox,shared}.php "$site/reports/"
  config "$data" "$hash" "${1-}"
  local port=$((20000 + RANDOM % 20000))
  url=http://127.0.0.1:$port/reports
  PHP_CLI_SERVER_WORKERS=6 setsid php -S "127.0.0.1:$port" -t "$site" > "$root/log" 2>&1 &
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
sign_in() { jar=; form do=signin "password=${1-$password}"; jar=$(sed -n 's/^Set-Cookie: \(janitor_inbox=[^;]*\).*/\1/Ip' "$head" | tail -1); }
token() { get inbox.php; sed -n 's/.*name="token" value="\([0-9a-f]*\)".*/\1/p' "$out" | head -1; }
newest() { ls "$data/${1-inbox}" | sort -r | head -1; }

letter() { # title, text, rest, contact, picture as a file
  php -r '
    [, $to, $title, $text, $rest, $contact, $picture] = $argv + array_fill(0, 7, "");
    $sent = ["title" => $title, "text" => $text, "rest" => $rest] + ($contact === "" ? [] : ["contact" => $contact]);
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
    $of("2001:db8:1:2::1") === $of("2001:db8:1:2:9::") ? 1 : 0, $of("2001:db8:1:2::1") !== $of("2001:db8:1:3::1") ? 1 : 0;
' -- "$code")
check "a sender stays the same one with another address of the same line" same "$senders" 1111

echo "== what is taken and what is not"
fresh "'per_hour' => 1000"
for method in GET PUT DELETE OPTIONS HEAD; do
  status=$(curl -s -o "$out" -D "$head" -w '%{http_code}' $([ $method = HEAD ] && echo -I || echo -X $method) "$url/send.php")
  check "$method is refused" is 405
done
check "it says that only POST works" header 'Allow: POST'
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
for h in 'X-Content-Type-Options: nosniff' 'X-Robots-Tag: noindex' 'Cache-Control: no-store'; do check "it says $h" header "$h"; done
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

fresh "'per_hour' => 5"
for i in {1..12}; do letter "$i" "at once $i"; cp "$sent" "$temp/at-once-$i"; done
for i in {1..12}; do curl -s -w ' %{http_code}\n' -H 'Content-Type: application/json' --data-binary "@$temp/at-once-$i" "$url/send.php" > "$temp/answer-$i" & at[$i]=$!; done
wait "${at[@]}"
check "of twelve at once five get in" same "$(cat "$temp"/answer-* | grep -c ' 200$')" 5
check "and seven do not" same "$(cat "$temp"/answer-* | grep -c ' 429$')" 7
check "each has a number of its own" same "$(cat "$temp"/answer-* | grep ' 200$' | sort | tr -d '\n')" '{"number":"1"} 200{"number":"2"} 200{"number":"3"} 200{"number":"4"} 200{"number":"5"} 200'
check "five are there" count inbox 5
check "really more than one worked on them" test "$(grep -o '^\[[0-9]*\]' "$root/log" | sort -u | wc -l)" -ge 3
flock "$data/lock" sleep 2 &
sleep 0.3; from=$(date +%s%N); letter wait wait; post "$sent"
check "nobody counts while another one does" test $((($(date +%s%N) - from) / 1000000)) -ge 1200

echo "== the data folder"
fresh
for folder in "$site/kept" "$site" "$site/reports/kept" "$root/none/../site/kept" "$root/site/reports/../kept" reports ''; do
  config "$folder" "$hash"
  post "$app"; check "refused as a data folder: «${folder#"$root"}»" is 503
done
check "nothing was even made there" same "$(find "$site" -mindepth 2 | sort | xargs -n1 basename | tr '\n' ' ')" 'config.php inbox.php send.php shared.php '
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
for h in "Content-Security-Policy: default-src 'none'; img-src 'self'; style-src 'nonce-" 'X-Robots-Tag: noindex' 'X-Content-Type-Options: nosniff' 'Referrer-Policy: no-referrer' 'Cache-Control: .*no-store'; do check "it says $h" header "$h"; done
check "a stranger gets no cookie" not header Set-Cookie
check "the style has the mark of the header" same "$(sed -n 's/.*nonce="\([^"]*\)".*/\1/p' "$out")" "$(sed -n "s/.*'nonce-\([^']*\)'.*/\1/Ip" "$head")"
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/signin.html" && cp "$head" "$PAGES/signin.head"
for do in done delete back signout; do form "do=$do" "id=$id" token=; check "a stranger cannot do «$do»" count inbox 1; done
jar=janitor_inbox=0123456789abcdef0123456789abcdef; get inbox.php; check "a made up session is none" says 'type="password"'
jar='janitor_inbox=../counts.json'; get inbox.php; check "nor is a path" says 'type="password"'
check "strangers leave no sessions behind" count sessions 0
get inbox.php -H 'Host: example.org'; check "over an open line there is no field for a password" is 403
check "and really none" not says 'type="password"'
get inbox.php -H 'Host: example.org' -H 'X-Forwarded-Proto: https'; check "over an encrypted one there is" says 'type="password"'
for i in 1 2 3; do sign_in "wrong $i"; check "wrong password $i" is 403; done
check "it leads to no session" count sessions 0
sign_in; check "then even the right one has to wait" is 429
sign_in; check "and stays outside" same "$jar" ''
extra=(--interface 127.0.0.2); sign_in; extra=(); check "somebody else does not have to wait" test -n "$jar"
later() { php -r '$c = json_decode(file_get_contents($argv[1]), true); foreach ($c["tries"] as &$t) $t["until"] -= $argv[2]; file_put_contents($argv[1], json_encode($c));' -- "$data/counts.json" "$1"; }
later 31; sign_in 'wrong 4'; check "after half a minute there is one more try" says 'not the password'
later 31; sign_in; check "after that one it takes longer" is 429
later 30; sign_in; check "but it ends" test -n "$jar"
check "whoever gets in starts at zero again" same "$(php -r 'echo count(json_decode(file_get_contents($argv[1]), true)["tries"]);' -- "$data/counts.json")" 0
for i in {1..12}; do printf 'do=signin&password=wrong' | curl -s -o /dev/null -w '%{http_code}\n' --data-binary @- "$url/inbox.php" > "$temp/try-$i" & at[$i]=$!; done
wait "${at[@]}"
check "of twelve tries at once three are looked at" same "$(cat "$temp"/try-* | grep -c 403)" 3

echo "== the inbox for its owner"
fresh "'per_hour' => 1000"
sign_in
form do=signin "password=$password"; check "signing in twice does no harm" is 303
sign_in
for flag in secure HttpOnly SameSite=Strict; do check "the cookie is $flag" grep -qi "^Set-Cookie: janitor_inbox=.*; $flag" "$head"; done
check "after signing in it leads to the inbox" header 'Location: inbox.php'
get inbox.php; check "nothing there yet" says 'Nothing here.'
post "$app"; id=$(newest)
get "inbox.php?id=$id"
[ -n "${PAGES-}" ] && cp "$out" "$PAGES/report.html" && cp "$head" "$PAGES/report.head" && cp "$temp/good.png" "$PAGES/"
check "the words are there" says 'Die Liste bleibt leer.'
check "the details are there" says 'Windows 11 25H2 (26300.1)'
check "the contact is there" says 'somebody@example.org'
address=$(php -r 'preg_match("~href=\"(https://github[^\"]+)~", file_get_contents($argv[1]), $m); echo html_entity_decode($m[1], ENT_QUOTES);' -- "$out")
check "the address for GitHub is the one Janitor would have opened" same "$address" "$(cat "$here/issue.txt")"
check "the contact is not in it" not grep -qiE 'somebody|example\.org' <(php -r 'echo rawurldecode(rawurldecode($argv[1]));' -- "$address")
check "it opens in a new tab and says nothing about where it came from" says 'target="_blank" rel="noopener noreferrer" href="https://github.com/AbbadonTRD/Janitor/issues/new?title='
get "inbox.php?picture=$id"
check "the picture arrives as it was" cmp -s "$out" "$temp/good.png"
for h in 'Content-Type: image/png' 'X-Content-Type-Options: nosniff' "Content-Security-Policy: default-src 'none'; sandbox"; do check "the picture says $h" header "$h"; done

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
config "$data" "$hash"; sign_in; token=$(token)
form do=signout "token=$token"; get inbox.php; check "signed out is signed out" says 'type="password"'
sign_in; sed -i -E 's/until\|i:[0-9]+/until|i:1700000000/' "$data"/sessions/*; get inbox.php; check "after half a day the password is asked again" says 'type="password"'
sign_in; mv "$data/inbox" "$data/away"; touch "$data/inbox"; get inbox.php; check "when the storage is broken no path is told" not says "$root"
letter x x; post "$sent"; check "and Janitor hears that it did not work" test "$status" -ge 500

echo
echo "$passed right, $failed wrong"
[ "$failed" = 0 ] || { echo "--- the server said"; tail -30 "$root/log"; }
[ "$failed" = 0 ]
