<?php
// Plays GitHub for run.sh. It writes down every request, checks who asks, and behaves as the file «mode» says.
$folder = getenv('FAKE');
$mode = trim(file_get_contents("$folder/mode"));
$path = $_SERVER['REQUEST_URI'];
if ($path === '/') {
    exit;
}
$request = ['method' => $_SERVER['REQUEST_METHOD'], 'path' => $path, 'key' => $_SERVER['HTTP_AUTHORIZATION'] ?? '', 'body' => file_get_contents('php://input')];
file_put_contents("$folder/log", $request['method'] . " $path " . json_encode($request) . "\n", FILE_APPEND | LOCK_EX);
header('Content-Type: application/json');

function reply(int $status, array $what): never
{
    http_response_code($status);
    exit(json_encode($what));
}

/** Whether the bot signed this with its own key, and for no longer than GitHub allows. */
function is_bot(string $key, string $folder): bool
{
    $parts = explode('.', substr($key, 7));
    if (!str_starts_with($key, 'Bearer ') || count($parts) !== 3) {
        return false;
    }
    [$head, $claims, $signature] = array_map(fn ($p) => base64_decode(strtr($p, '-_', '+/')), $parts);
    $claims = json_decode($claims, true);
    $public = openssl_pkey_get_details(openssl_pkey_get_private(file_get_contents("$folder/key.pem")))['key'];
    return json_decode($head, true)['alg'] === 'RS256' && $claims['iss'] === 'Iv23test' && $claims['iat'] <= time() && $claims['exp'] > time()
        && $claims['exp'] - $claims['iat'] <= 600 && openssl_verify("$parts[0].$parts[1]", $signature, $public, OPENSSL_ALGO_SHA256) === 1;
}

if ($mode === 'slow') {
    sleep(3);
}
if (ctype_digit($mode)) {
    reply((int) $mode, ['message' => 'No']);
}
if ($path === '/app-manifests/good-code/conversions' && $request['method'] === 'POST') {
    reply(201, ['id' => 7, 'client_id' => 'Iv23test', 'slug' => 'janitor-issue-bot', 'name' => 'Janitor Issue Bot', 'html_url' => 'https://github.com/apps/janitor-issue-bot', 'pem' => file_get_contents("$folder/key.pem")]);
}
if ($path === '/repos/me/app/installation') {
    if (!is_bot($request['key'], $folder)) {
        reply(401, ['message' => 'A JSON web token could not be decoded']);
    }
    $mode === 'bot gone' ? reply(404, ['message' => 'Integration not found']) : null;
    $mode === 'not installed' ? reply(404, ['message' => 'Not Found']) : reply(200, ['id' => 99]);
}
if ($path === '/app/installations/99/access_tokens' && $request['method'] === 'POST') {
    $asked = json_decode($request['body'], true);
    if (!is_bot($request['key'], $folder) || $asked !== ['repositories' => ['app'], 'permissions' => ['issues' => 'write']]) {
        reply(401, ['message' => 'No']);
    }
    $mode === 'read only' ? reply(422, ['message' => 'The permissions requested are not granted to this installation.']) : reply(201, ['token' => 'ghs_for_one_hour']);
}
if ($path === '/repos/me/app/issues' && $request['method'] === 'POST') {
    if ($request['key'] !== 'Bearer ghs_for_one_hour') {
        reply(401, ['message' => 'Bad credentials']);
    }
    $title = json_decode($request['body'], true)['title'];
    $mode === 'no issues' ? reply(410, ['message' => 'Issues are disabled for this repo']) : null;
    $mode === 'slow issues' ? sleep(1) : null;
    if ($mode === 'picky' && str_contains($title, 'refuse me')) {
        reply(422, ['message' => 'Validation Failed']);
    }
    if ($mode === 'picky' && str_contains($title, 'break it')) {
        reply(500, []);
    }
    $number = file_put_contents("$folder/issues", '.', FILE_APPEND | LOCK_EX) ? filesize("$folder/issues") : 0;
    $mode === 'bad gateway' ? reply(502, []) : null;
    // Nobody will ever know that this one was made.
    $mode === 'hangs up' ? posix_kill(getmypid(), SIGKILL) : null;
    reply(201, ['number' => $number, 'html_url' => "https://github.com/me/app/issues/$number"]);
}
reply(404, ['message' => 'Not Found']);
