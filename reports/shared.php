<?php
// What send.php and inbox.php have in common. Opened on its own it does nothing.
declare(strict_types=1);

/** The same as in core/src/receiver.rs. */
const LARGEST = 6 * 1024 * 1024;
/** After that a report goes away by itself, read or not. */
const DAYS = 180;
/** When it came, and a part nobody can guess. The only thing from outside that ever becomes part of a path. */
const ID = '/^\d{10}-[0-9a-f]{32}$/D';
const FILES = ['report.json', 'picture.png'];

ini_set('display_errors', '0');
umask(0077);
header('X-Content-Type-Options: nosniff');
header('X-Robots-Tag: noindex, nofollow');
header('Referrer-Policy: no-referrer');
header('Cache-Control: no-store');

/** What config.php says, or a sentence about what is wrong with it. Then nothing works. */
function settings(): array|string
{
    $settings = is_file(__DIR__ . '/config.php') ? require __DIR__ . '/config.php' : null;
    if (!is_array($settings)) {
        return 'There is no config.php yet. README.md says how to make one.';
    }
    $settings += ['data' => '', 'password' => '', 'per_hour' => 10, 'per_day' => 200, 'megabytes' => 300,
        'repo' => 'AbbadonTRD/Janitor', 'issues_per_day' => 30, 'github' => 'https://api.github.com'];
    $data = data_folder((string) $settings['data']);
    if ($data === null) {
        return 'The data folder in config.php is missing, cannot be written to, or lies where a browser can open it.';
    }
    return ['data' => $data] + $settings;
}

/** A hash, not the password itself. */
function has_password(array $settings): bool
{
    return password_get_info((string) $settings['password'])['algo'] !== null;
}

/** The real path of the data folder, but only if no browser can get at it. */
function data_folder(string $wanted): ?string
{
    // Nobody can be sure where a path begins that does not begin at the top.
    if (!str_starts_with($wanted, '/')) {
        return null;
    }
    $folder = realpath($wanted);
    if ($folder === false) {
        $parent = realpath(dirname($wanted));
        if ($parent === false) {
            return null;
        }
        $folder = rtrim($parent, '/') . '/' . basename($wanted);
    }
    if (is_public($folder)) {
        return null;
    }
    foreach (['', '/inbox', '/archive', '/coming', '/sessions'] as $part) {
        if (!is_dir($folder . $part) && !@mkdir($folder . $part, 0700) && !is_dir($folder . $part)) {
            return null;
        }
    }
    return is_writable($folder) ? $folder : null;
}

function is_public(string $folder): bool
{
    foreach ([realpath($_SERVER['DOCUMENT_ROOT'] ?? ''), __DIR__] as $open) {
        if ($open === false || str_starts_with("$folder/", rtrim($open, '/') . '/')) {
            return true;
        }
    }
    // On shared hosting one domain often lies in the folder of another one, and that one hands out all of it.
    return preg_match('~/(public_html|htdocs|httpdocs)/~i', "$folder/") === 1;
}

/** One after the other, so that two at once are counted as two. */
function locked(string $data, callable $do): mixed
{
    $lock = fopen("$data/lock", 'c');
    if (!$lock || !flock($lock, LOCK_EX)) {
        throw new RuntimeException('no lock');
    }
    try {
        return $do();
    } finally {
        flock($lock, LOCK_UN);
        fclose($lock);
    }
}

/** All of it or nothing. */
function save(string $file, string $content): void
{
    if (file_put_contents("$file.new", $content) !== strlen($content) || !rename("$file.new", $file)) {
        throw new RuntimeException('not saved');
    }
}

/** What was counted today. The salt changes every day, so nobody can be found in the numbers of yesterday. */
function counts(string $data): array
{
    $counts = json_decode((string) @file_get_contents("$data/counts.json"), true);
    $counts = is_array($counts) ? $counts : [];
    if (($counts['day'] ?? '') !== gmdate('Y-m-d')) {
        $salt = bin2hex(random_bytes(32));
        $number = $counts['number'] ?? 0;
        $counts = ['day' => gmdate('Y-m-d'), 'salt' => $salt, 'number' => $number, 'reports' => [], 'senders' => [], 'tries' => []];
    }
    return $counts;
}

/** Stands for a sender in the numbers of today. The address itself is written down nowhere. */
function sender(string $salt): string
{
    $address = (string) @inet_pton($_SERVER['REMOTE_ADDR'] ?? '');
    if (str_starts_with($address, str_repeat("\0", 10) . "\xff\xff")) {
        $address = substr($address, 12);
    } elseif (strlen($address) === 16) {
        // Everybody has countless addresses of the new kind. The first half stays the same.
        $address = substr($address, 0, 8);
    }
    return hash_hmac('sha256', $address, $salt);
}

/** The reports in a folder, the newest first. */
function ids(string $folder): array
{
    $ids = preg_grep(ID, scandir($folder) ?: []);
    rsort($ids, SORT_STRING);
    return $ids;
}

function report(string $data, string $id): ?array
{
    if (!preg_match(ID, $id)) {
        return null;
    }
    foreach (['inbox', 'archive'] as $box) {
        $folder = "$data/$box/$id";
        $report = json_decode((string) @file_get_contents("$folder/report.json"), true);
        if (is_array($report)) {
            return ['id' => $id, 'box' => $box, 'folder' => $folder, 'picture' => is_file("$folder/picture.png")] + $report;
        }
    }
    return null;
}

/** Takes away the headings that are only there for GitHub. */
function plain(string $text, string $before, string $after): string
{
    $framed = str_starts_with($text, $before) && str_ends_with($text, $after) && strlen($text) >= strlen($before . $after);
    return $framed ? substr($text, strlen($before), strlen($text) - strlen($before . $after)) : $text;
}

function drop(string $folder): void
{
    foreach (FILES as $file) {
        @unlink("$folder/$file");
        @unlink("$folder/$file.new");
    }
    @rmdir($folder);
}

/** Takes away what is too old. There is no clock on a shared server, so this runs whenever somebody comes by. */
function sweep(string $data): void
{
    foreach (['inbox' => DAYS, 'archive' => DAYS, 'coming' => 1] as $box => $days) {
        foreach (ids("$data/$box") as $id) {
            if ((int) $id < time() - $days * 86400) {
                drop("$data/$box/$id");
            }
        }
    }
}

/** Bytes of everything that is kept. */
function size(string $data): int
{
    $size = 0;
    foreach (['inbox', 'archive', 'coming'] as $box) {
        foreach (ids("$data/$box") as $id) {
            foreach (FILES as $file) {
                $size += (int) @filesize("$data/$box/$id/$file");
            }
        }
    }
    return $size;
}
