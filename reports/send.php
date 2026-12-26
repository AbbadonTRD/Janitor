<?php
// Takes one report from an app and puts it where only inbox.php can show it.
declare(strict_types=1);
require __DIR__ . '/shared.php';
require __DIR__ . '/github.php';

/** In bytes, with room for letters that need four of them. */
const MOST = ['title' => 1000, 'text' => 50000, 'rest' => 50000, 'contact' => 1000];
/** Points on each side of a picture. */
const SIDE = 10000;

function answer(int $status, array $what): never
{
    $answer = json_encode($what);
    http_response_code($status);
    header('Content-Type: application/json');
    header('Content-Length: ' . strlen($answer));
    exit($answer);
}

/** The reason is a fixed word. Nothing that came in ever goes back out. */
function refuse(int $status, string $why): never
{
    answer($status, ['error' => $why]);
}

/** A whole PNG from the first to the last byte, with nothing behind it. */
function is_png(string $file): bool
{
    if (!str_starts_with($file, "\x89PNG\r\n\x1a\n")) {
        return false;
    }
    $size = @getimagesizefromstring($file);
    if (!$size || $size[2] !== IMAGETYPE_PNG || min($size[0], $size[1]) < 1 || max($size[0], $size[1]) > SIDE) {
        return false;
    }
    for ($at = 8; $at + 12 <= strlen($file); $at += 12 + $length) {
        $length = unpack('N', $file, $at)[1];
        if ($length > strlen($file) - $at - 12) {
            return false;
        }
        $part = substr($file, $at + 4, 4 + $length);
        if (crc32($part) !== unpack('N', $file, $at + 8 + $length)[1]) {
            return false;
        }
        if (str_starts_with($part, 'IEND')) {
            return $at + 12 + $length === strlen($file);
        }
    }
    return false;
}

/** The words and the picture of a report. Anything unexpected ends here. */
function read_report(string $body, array $apps): array
{
    $sent = json_decode($body, true, 2);
    if (!is_array($sent) || array_diff_key($sent, MOST + ['picture' => 0, 'public' => 0, 'app' => 0]) || !is_bool($sent['public'] ?? false)) {
        refuse(400, 'form');
    }
    // Only what is in the list. Otherwise anybody could choose where the bot writes.
    $app = $sent['app'] ?? array_key_first($apps);
    if (!is_string($app) || !isset($apps[$app])) {
        refuse(400, 'form');
    }
    $words = ['app' => $app];
    foreach (MOST as $name => $most) {
        $words[$name] = $sent[$name] ?? '';
        if (!is_string($words[$name])) {
            refuse(400, 'form');
        }
        if (strlen($words[$name]) > $most) {
            refuse(413, 'tooLarge');
        }
    }
    foreach (['text', 'rest'] as $block) {
        $words[$block] = preg_replace('/[\x00-\x08\x0b-\x1f\x7f]+/', '', $words[$block]);
    }
    if (trim($words['text']) === '') {
        refuse(400, 'form');
    }
    foreach (['title', 'contact'] as $line) {
        $words[$line] = trim(preg_replace('/[\x00-\x1f\x7f]+/', ' ', $words[$line]));
    }
    // Only an app that says so to the person sends this. Everything else stays in the inbox.
    $words['public'] = $sent['public'] ?? false;
    $picture = $sent['picture'] ?? null;
    if ($picture !== null) {
        $picture = is_string($picture) ? base64_decode($picture, true) : false;
        if ($picture === false || !is_png($picture)) {
            refuse(400, 'picture');
        }
    }
    return [$words, $picture];
}

/** Keeps the report if there is room for it. The status and the answer. */
function take(array $settings, string $body, array $words, ?string $picture): array
{
    $data = $settings['data'];
    sweep($data);
    $counts = counts($data);
    // The answer got lost on its way, so the app sends the same once more: it stays one report with one number.
    $same = hash_hmac('sha256', $body, $counts['salt']);
    if (isset($counts['reports'][$same])) {
        return [200, ['number' => $counts['reports'][$same]]];
    }
    $sender = sender($counts['salt']);
    $hour = array_filter($counts['senders'][$sender] ?? [], fn (int $at) => $at > time() - 3600);
    if (count($hour) >= $settings['per_hour'] || count($counts['reports']) >= $settings['per_day']) {
        return [429, ['error' => 'busy']];
    }
    $most = $settings['megabytes'] * 1024 * 1024;
    $size = size($data) + strlen($body);
    // Pictures need the most room by far. From the middle on it is kept for words, so that nobody can fill it up in an hour.
    if ($picture !== null && $size > $most / 2) {
        [$size, $picture] = [$size - strlen($body) + strlen(json_encode($words)), null];
        $words['noRoom'] = true;
    }
    if ($size > $most) {
        return [507, ['error' => 'full']];
    }
    // The bot only writes so many issues in a day. One sender alone must not use them all up.
    if ($words['public']) {
        $public = $counts['public'][$sender] = ($counts['public'][$sender] ?? 0) + 1;
        $words += $public > $settings['public_per_sender'] ? ['held' => true] : [];
    }
    $number = (string) ++$counts['number'];
    $id = time() . '-' . bin2hex(random_bytes(16));
    $coming = "$data/coming/$id";
    if (!mkdir($coming, 0700)) {
        throw new RuntimeException('no folder');
    }
    save("$coming/report.json", json_encode(['number' => $number] + $words, JSON_THROW_ON_ERROR));
    if ($picture !== null) {
        save("$coming/picture.png", $picture);
    }
    if (!rename($coming, "$data/inbox/$id")) {
        throw new RuntimeException('not moved');
    }
    $counts['senders'][$sender] = [...$hour, time()];
    $counts['reports'][$same] = $number;
    save("$data/counts.json", json_encode($counts, JSON_THROW_ON_ERROR));
    return [200, ['number' => $number]];
}

try {
    if (($_SERVER['REQUEST_METHOD'] ?? '') !== 'POST') {
        header('Allow: POST');
        refuse(405, 'method');
    }
    if (strtolower(trim(explode(';', $_SERVER['CONTENT_TYPE'] ?? '')[0])) !== 'application/json') {
        refuse(415, 'type');
    }
    if ((int) ($_SERVER['CONTENT_LENGTH'] ?? 0) > LARGEST) {
        refuse(413, 'tooLarge');
    }
    $settings = settings();
    // Without a password nobody could ever read it.
    if (is_string($settings) || !has_password($settings)) {
        refuse(503, 'notReady');
    }
    $body = (string) file_get_contents('php://input', false, null, 0, LARGEST + 1);
    if (strlen($body) > LARGEST) {
        refuse(413, 'tooLarge');
    }
    [$words, $picture] = read_report($body, $settings['apps']);
    [$status, $what] = locked($settings['data'], fn () => take($settings, $body, $words, $picture));
} catch (Throwable) {
    refuse(500, 'server');
}
if ($status === 200) {
    register_shutdown_function(file_issues_afterwards(...), $settings, false);
}
answer($status, $what);
