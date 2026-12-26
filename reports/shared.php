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

/** What every answer says to the browser. The same stands in .htaccess for what the web server answers by itself. */
const SAFE = [
    // Without includeSubDomains, because the addresses below this one may belong to something else.
    'Strict-Transport-Security: max-age=63072000',
    // A page that needs more says so itself.
    "Content-Security-Policy: default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
    'X-Frame-Options: DENY',
    'X-Content-Type-Options: nosniff',
    'Referrer-Policy: no-referrer',
    'Permissions-Policy: accelerometer=(), autoplay=(), bluetooth=(), browsing-topics=(), camera=(), display-capture=(), fullscreen=(), geolocation=(), gyroscope=(), hid=(), magnetometer=(), microphone=(), midi=(), payment=(), publickey-credentials-get=(), screen-wake-lock=(), serial=(), usb=(), xr-spatial-tracking=()',
    'Cross-Origin-Opener-Policy: same-origin',
    'Cross-Origin-Embedder-Policy: require-corp',
    'Cross-Origin-Resource-Policy: same-origin',
    'X-Robots-Tag: noindex, nofollow',
    'Cache-Control: no-store',
];

ini_set('display_errors', '0');
umask(0077);
header_remove('X-Powered-By');
array_map(header(...), SAFE);

/** What config.php says, or a sentence about what is wrong with it. Then nothing works. */
function settings(): array|string
{
    $settings = is_file(__DIR__ . '/config.php') ? require __DIR__ . '/config.php' : null;
    if (!is_array($settings)) {
        return 'There is no config.php yet. README.md says how to make one.';
    }
    $settings += ['data' => '', 'password' => '', 'per_hour' => 10, 'per_day' => 200, 'megabytes' => 300,
        'issues_per_day' => 30, 'public_per_sender' => 3, 'github' => 'https://api.github.com', 'apps' => require __DIR__ . '/apps.php'];
    if (!are_apps($settings['apps'])) {
        return 'The list in apps.php is not right. Every app needs a short name out of small letters, digits and hyphens, a name to show, and a repository like “owner/name”.';
    }
    $data = data_folder((string) $settings['data']);
    if ($data === null) {
        return 'The data folder in config.php is missing, cannot be written to, or lies where a browser can open it.';
    }
    return ['data' => $data] + $settings;
}

function are_apps(mixed $apps): bool
{
    foreach (is_array($apps) ? $apps : [] as $key => $app) {
        [$name, $repo] = is_array($app) ? [$app['name'] ?? null, $app['repo'] ?? null] : [null, null];
        if (!preg_match('/^[a-z0-9-]{1,40}$/D', (string) $key) || !is_string($name) || trim($name) === ''
            || !is_string($repo) || !preg_match('~^[\w-]+/(?!\.+$)[\w.-]+$~D', $repo)) {
            return false;
        }
    }
    return is_array($apps) && $apps;
}

/** The app a report came from. One that is not in the list any more has no repository. */
function app(array $settings, array $report): array
{
    $key = $report['app'] ?? array_key_first($settings['apps']);
    return ['key' => $key] + ($settings['apps'][$key] ?? ['name' => $key, 'repo' => null]);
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
function locked(string $data, callable $do, string $name = 'lock'): mixed
{
    $lock = fopen("$data/$name", 'c');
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
        $counts = ['day' => gmdate('Y-m-d'), 'salt' => $salt, 'number' => $number, 'reports' => [], 'senders' => [], 'public' => []];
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
        // Everybody has countless addresses of the new kind, and many a line even has thousands of networks.
        $address = substr($address, 0, 6);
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

/** A field of a form, a cookie or an address. A list instead of a text counts as nothing. */
function given(array $from, string $name): string
{
    return is_string($from[$name] ?? null) ? $from[$name] : '';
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
