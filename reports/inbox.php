<?php
// The private inbox: what Janitor sent, for the one person who knows the password.
declare(strict_types=1);
require __DIR__ . '/shared.php';
require __DIR__ . '/github.php';

const ISSUES = 'https://github.com/AbbadonTRD/Janitor/issues/new';
/** Takes a description of a bot, so that its owner only has to agree. */
const NEW_BOT = 'https://github.com/settings/apps/new';
const COOKIE = 'janitor_inbox';
/** After that the password is asked again. */
const HOURS = 12;

define('NONCE', base64_encode(random_bytes(16)));
define('POLICY', "Content-Security-Policy: default-src 'none'; img-src 'self'; style-src 'nonce-" . NONCE . "'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'");
header(POLICY);

const STYLE = <<<'CSS'
:root { color-scheme: dark; --base: #222426; --text: #f0f1f2; --muted: #bdc0c3; --line: #3b3e41; --field: #1a1b1d; --hover: #2c2f32; --accent: #2f5fa8; --link: #9dbdf0; }
@media (prefers-color-scheme: light) {
  :root { color-scheme: light; --base: #eef1f3; --text: #14181b; --muted: #454c52; --line: #c3cacf; --field: #fff; --hover: #e0e5e9; --accent: #1f4b8f; --link: #1f4b8f; }
}
* { box-sizing: border-box; }
body { margin: 0 auto; max-width: 860px; padding: 20px; background: var(--base); color: var(--text); font: 16px/1.5 system-ui, sans-serif; overflow-wrap: anywhere; }
header { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 20px; padding-bottom: 12px; border-bottom: 1px solid var(--line); }
header form { margin-left: auto; }
h1 { margin: 24px 0 4px; font-size: 24px; line-height: 1.25; }
h2 { margin: 24px 0 8px; font-size: 16px; }
p { margin: 0 0 12px; }
a { color: var(--link); }
.on { color: var(--text); font-weight: 600; text-decoration: none; }
.small { color: var(--muted); font-size: 14px; }
ol { margin: 0 0 20px; padding-left: 20px; }
ul { margin: 12px 0 0; padding: 0; list-style: none; }
ul li { border-bottom: 1px solid var(--line); }
ul li a { display: block; padding: 12px 0; color: inherit; text-decoration: none; }
ul li a:hover b { text-decoration: underline; }
ul li b, ul li span { display: block; }
pre { margin: 0; padding: 12px 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--field); font: inherit; white-space: pre-wrap; }
pre.code { font: 13px/1.6 ui-monospace, Consolas, monospace; }
img { display: block; max-width: 100%; border: 1px solid var(--line); border-radius: 8px; }
.do { display: flex; flex-wrap: wrap; align-items: start; gap: 8px; margin: 28px 0 0; }
button, .button, summary { display: inline-block; padding: 8px 18px; border: 1px solid var(--muted); border-radius: 6px; background: none; color: var(--text); font: inherit; text-decoration: none; cursor: pointer; list-style: none; }
summary::-webkit-details-marker { display: none; }
:is(button, .button, summary):hover { background: var(--hover); }
.main, .main:hover { border-color: var(--accent); background: var(--accent); color: #fff; font-weight: 600; }
details[open] summary { margin-bottom: 8px; }
label { display: block; margin-bottom: 12px; max-width: 360px; }
input { display: block; width: 100%; margin-top: 4px; padding: 8px 12px; border: 1px solid var(--muted); border-radius: 6px; background: var(--field); color: inherit; font: inherit; }
CSS;

function e(string $text): string
{
    return htmlspecialchars($text, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8');
}

/** `$inside` is HTML, everything that came from somebody has been through `e`. */
function show(string $title, string $inside, int $status = 200): never
{
    http_response_code($status);
    header('Content-Type: text/html; charset=utf-8');
    $title = e($title);
    $page = '<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">'
        . "<title>$title</title><style nonce=\"" . NONCE . '">' . STYLE . "</style></head><body>$inside</body></html>\n";
    header('Content-Length: ' . strlen($page));
    exit($page);
}

function message(string $title, string $text, int $status): never
{
    show($title, '<h1>' . e($title) . '</h1><p>' . e($text) . '</p><p><a href="inbox.php">To the inbox</a></p>', $status);
}

function go(string $where = ''): never
{
    header("Location: inbox.php$where", true, 303);
    exit;
}

/** A field of a form or an address. A list instead of a text counts as nothing. */
function given(array $from, string $name): string
{
    return is_string($from[$name] ?? null) ? $from[$name] : '';
}

/** A password never travels in the open. Only on the machine itself, for the tests, there is no line to listen to. */
function is_encrypted(): bool
{
    return !in_array($_SERVER['HTTPS'] ?? 'off', ['', 'off'], true)
        || ($_SERVER['HTTP_X_FORWARDED_PROTO'] ?? '') === 'https'
        || preg_match('/^127\.0\.0\.1(:\d+)?$/D', $_SERVER['HTTP_HOST'] ?? '') === 1;
}

/**
 * As long as config.php has no password. Whoever finds this page first gains nothing: it only turns a password into
 * a line, and only somebody who can change the files can put that line into config.php.
 */
function choose_password(bool $post): never
{
    $note = 'Nobody can sign in yet. Choose a password with at least 12 characters. This page turns it into a line for config.php and keeps nothing.';
    if ($post) {
        $password = given($_POST, 'password');
        if ($password !== given($_POST, 'again')) {
            $note = 'The two passwords are not the same.';
        } elseif (strlen($password) < 12 || strlen($password) > 72 || str_contains($password, "\0")) {
            $note = 'The password needs at least 12 and at most 72 characters.';
        } else {
            $line = "'password' => '" . password_hash($password, PASSWORD_BCRYPT) . "',";
            show('Your line for config.php', '<h1>Your line for config.php</h1><p>Put it in place of the line that begins with <code>\'password\'</code>. '
                . 'The password cannot be read from it. Then open this page again and sign in.</p><pre class="code">' . e($line) . '</pre>');
        }
    }
    show('Choose a password', '<h1>Choose a password</h1><p>' . e($note) . '</p><form method="post">'
        . '<label>Password<input type="password" name="password" autocomplete="new-password" required></label>'
        . '<label>Once more<input type="password" name="again" autocomplete="new-password" required></label>'
        . '<button class="main">Make the line</button></form>');
}

/** Counts a try before anybody looks at the password, so many at once gain nothing. */
function may_try(string $data): bool
{
    return locked($data, function () use ($data) {
        $counts = counts($data);
        $who = sender($counts['salt']);
        ['tries' => $tries, 'until' => $until] = $counts['tries'][$who] ?? ['tries' => 0, 'until' => 0];
        if ($until > time()) {
            return false;
        }
        $tries++;
        // Three are free. Then it takes half a minute, and every wrong one doubles that, up to an hour.
        $wait = $tries < 3 ? 0 : min(3600, 30 * 2 ** min(10, $tries - 3));
        $counts['tries'][$who] = ['tries' => $tries, 'until' => time() + $wait];
        save("$data/counts.json", json_encode($counts, JSON_THROW_ON_ERROR));
        return true;
    });
}

function forget_tries(string $data): void
{
    locked($data, function () use ($data) {
        $counts = counts($data);
        unset($counts['tries'][sender($counts['salt'])]);
        save("$data/counts.json", json_encode($counts, JSON_THROW_ON_ERROR));
    });
}

function prepare_session(string $data): void
{
    session_name(COOKIE);
    // Not in the folder that everybody on a shared server uses.
    session_save_path("$data/sessions");
    ini_set('session.use_strict_mode', '1');
    ini_set('session.use_only_cookies', '1');
    ini_set('session.gc_maxlifetime', (string) (HOURS * 3600));
    ini_set('session.gc_probability', '1');
    ini_set('session.gc_divisor', '10');
    // Lax and not Strict, so that a link from GitHub finds its owner signed in. Whatever changes something needs a form with a token.
    session_set_cookie_params(['lifetime' => 0, 'path' => '/', 'secure' => true, 'httponly' => true, 'samesite' => 'Lax']);
}

/** A stranger gets no session, so nobody can fill the folder with them. */
function signed_in(array $settings): bool
{
    $id = given($_COOKIE, COOKIE);
    if (!preg_match('/^[A-Za-z0-9,-]{20,256}$/D', $id) || !is_file("{$settings['data']}/sessions/sess_$id")) {
        return false;
    }
    session_start();
    // A new password ends what began with the old one.
    if (($_SESSION['until'] ?? 0) > time() && ($_SESSION['for'] ?? '') === hash('sha256', $settings['password'])) {
        return true;
    }
    session_destroy();
    return false;
}

function sign_in(array $settings, bool $post): never
{
    $note = '';
    $status = 200;
    // Somebody came by a link from GitHub.
    $id = given($post ? $_POST : $_GET, 'id');
    $id = preg_match(ID, $id) ? $id : '';
    if ($post && given($_POST, 'do') === 'signin') {
        if (!may_try($settings['data'])) {
            [$note, $status] = ['Too many wrong passwords. Wait a while, then try again.', 429];
        } elseif (password_verify(given($_POST, 'password'), $settings['password'])) {
            forget_tries($settings['data']);
            session_start();
            session_regenerate_id(true);
            $_SESSION = ['until' => time() + HOURS * 3600, 'for' => hash('sha256', $settings['password']), 'token' => bin2hex(random_bytes(32))];
            go($id ? "?id=$id" : '');
        } else {
            [$note, $status] = ['That is not the password.', 403];
        }
    }
    show('Janitor inbox', '<h1>Janitor inbox</h1>' . ($note ? '<p role="alert">' . e($note) . '</p>' : '')
        . '<form method="post" action="inbox.php"><input type="hidden" name="do" value="signin">'
        . ($id ? '<input type="hidden" name="id" value="' . e($id) . '">' : '')
        . '<label>Password<input type="password" name="password" autocomplete="current-password" autofocus required></label>'
        . '<button class="main">Sign in</button></form>', $status);
}

/** A button that changes something. */
function button(string $do, string $label, string $token, string $id = '', string $class = ''): string
{
    return '<form method="post" action="inbox.php"><input type="hidden" name="do" value="' . e($do) . '"><input type="hidden" name="id" value="' . e($id) . '">'
        . '<input type="hidden" name="token" value="' . e($token) . '"><button class="' . e($class) . '">' . e($label) . '</button></form>';
}

function disconnect(string $data): never
{
    // Not in the middle of somebody writing into it, or the key would be back.
    locked($data, fn () => @unlink("$data/github.json"));
    go('?github');
}

function change(string $data): never
{
    $do = given($_POST, 'do');
    if ($do === 'signout') {
        session_destroy();
        setcookie(COOKIE, '', ['expires' => 1, 'path' => '/', 'secure' => true, 'httponly' => true, 'samesite' => 'Lax']);
        go();
    }
    $box = locked($data, function () use ($data, $do) {
        $report = report($data, given($_POST, 'id'));
        if (!$report) {
            return null;
        }
        $to = ['done' => 'archive', 'back' => 'inbox'][$do] ?? null;
        if ($do === 'delete') {
            drop($report['folder']);
        } elseif ($to && $to !== $report['box'] && !rename($report['folder'], "$data/$to/{$report['id']}")) {
            throw new RuntimeException('not moved');
        }
        return $report['box'];
    });
    if (!$box) {
        message('Not there any more', 'This report was deleted, or it was too old.', 404);
    }
    go($box === 'archive' ? '?box=archive' : '');
}

function send_picture(string $data, string $id): never
{
    $report = report($data, $id);
    if (!$report || !$report['picture']) {
        message('No picture', 'There is no such picture.', 404);
    }
    header("Content-Security-Policy: default-src 'none'; sandbox");
    header('Content-Type: image/png');
    header('Content-Disposition: inline; filename="janitor-report-' . (int) $report['number'] . '.png"');
    readfile("{$report['folder']}/picture.png");
    exit;
}

function encode(string $text): string
{
    return str_replace('%20', '+', rawurlencode($text));
}

/** How long it gets on the way through signing in to GitHub. */
function length(string $encoded): int
{
    return strlen(rawurlencode($encoded));
}

function fit(string $text, int $room): string
{
    $whole = encode($text);
    if (length($whole) <= $room) {
        return $whole;
    }
    $cut = encode("\n\n[shortened]\n");
    $left = max(0, $room - length($cut));
    $out = '';
    foreach (preg_split('//u', $text, -1, PREG_SPLIT_NO_EMPTY) as $letter) {
        $next = encode($letter);
        $left -= length($next);
        if ($left < 0) {
            break;
        }
        $out .= $next;
    }
    return $out . $cut;
}

/**
 * A new issue with everything filled in, which still has to be sent on GitHub. The same as issue_url in
 * core/src/report.rs, where the numbers are explained. It does not get to know the contact.
 */
function issue_url(string $title, string $text, string $rest): string
{
    preg_match('/^.{0,120}/us', trim($title), $short);
    $head = ISSUES . '?title=' . encode(($short[0] ?? '') ?: 'Problem in Janitor') . '&body=';
    $rest = fit($rest, 3800);
    return $head . fit($text, max(0, 6700 - length($head) - length($rest))) . $rest;
}

function top(string $data, string $box, string $token): string
{
    $links = '';
    foreach (['inbox' => 'Inbox', 'archive' => 'Archive'] as $name => $label) {
        $label .= ' (' . count(ids("$data/$name")) . ')';
        $links .= '<a href="inbox.php' . ($name === 'archive' ? '?box=archive' : '') . '"' . ($name === $box ? ' class="on"' : '') . ">$label</a>";
    }
    $links .= '<a href="inbox.php?github"' . ($box === 'github' ? ' class="on"' : '') . '>GitHub</a>';
    return "<header>$links" . button('signout', 'Sign out', $token) . '</header>';
}

function show_report(array $settings, string $id, string $token): never
{
    $data = $settings['data'];
    $report = report($data, $id);
    if (!$report) {
        message('Not there any more', 'This report was deleted, or it was too old.', 404);
    }
    ['id' => $id, 'title' => $title, 'text' => $text, 'rest' => $rest, 'contact' => $contact, 'box' => $box] = $report;
    $name = $title === '' ? 'No title' : $title;
    $number = (int) $report['number'];
    $details = plain($rest, "\n\n### Technical details\n```\n", "\n```\n");
    show("$number: $name", top($data, $box, $token)
        . '<h1>' . e($name) . "</h1><p class=\"small\">Report $number, " . gmdate('Y-m-d H:i', (int) $id) . ' UTC. ' . on_github($settings, $report) . '</p>'
        . '<h2>What happened</h2><pre>' . e(plain($text, "### What happened\n", '')) . '</pre>'
        . ($contact === '' ? '' : '<h2>Contact</h2><pre>' . e($contact) . '</pre><p class="small">Only you see this. It does not go to GitHub.</p>')
        . ($report['picture'] ? '<h2>Picture</h2><a href="inbox.php?picture=' . e($id) . '"><img src="inbox.php?picture=' . e($id) . '" alt="Picture of the window"></a>'
            . '<p class="small">It does not go to GitHub by itself. Drag it into the issue there if it may be public.</p>' : '')
        . ($details === '' ? '' : '<h2>Technical details</h2><pre class="code">' . e($details) . '</pre>')
        . '<div class="do">' . (in_array($report['issue'] ?? '', ['refused', 'unclear'], true) ? '<a class="button main" target="_blank" rel="noopener noreferrer" href="' . e(issue_url($title, $text, $rest)) . '">Write the issue yourself</a>' : '')
        . ($box === 'inbox' ? button('done', 'Done', $token, $id) : button('back', 'Back to the inbox', $token, $id))
        . '<details><summary>Delete</summary>' . button('delete', 'Yes, delete it for good', $token, $id) . '</details></div>');
}

/** Where a report stands on its way to GitHub. */
function on_github(array $settings, array $report): string
{
    $issue = $report['issue'] ?? '';
    // Only what looks like GitHub becomes a link.
    if (preg_match('~^https://github\.com/[\w./-]+$~D', $issue)) {
        return 'It is <a href="' . e($issue) . '" target="_blank" rel="noopener noreferrer">an issue on GitHub</a>.';
    }
    $list = '<a href="https://github.com/' . e($settings['repo']) . '/issues" target="_blank" rel="noopener noreferrer">Look there</a>';
    return match (true) {
        $issue === 'refused' => 'GitHub did not take it from the bot.',
        $issue === 'unclear' => "GitHub did not answer when the bot sent it, so it may be an issue or not. $list before you write one yourself.",
        ($report['public'] ?? false) !== true => 'It was promised to stay private, so it does not go to GitHub.',
        $report['box'] === 'archive' => 'It did not go to GitHub before you put it here.',
        (bool) bot($settings['data']) => 'The bot makes an issue out of it by itself.',
        default => 'It becomes an issue as soon as there is <a href="inbox.php?github">a bot</a>.',
    };
}

/** Comes back from GitHub together with the new bot, so that nobody can slip in one of their own. */
function state(string $token): string
{
    return hash_hmac('sha256', 'a new bot', $token);
}

function show_github(array $settings, string $token): never
{
    $bot = bot($settings['data']);
    $repo = e($settings['repo']);
    $issues = "<a href=\"https://github.com/$repo/issues\" target=\"_blank\" rel=\"noopener noreferrer\">$repo</a>";
    $top = top($settings['data'], 'github', $token);
    if ($bot) {
        // Looks for itself, so that this page is right at once after something was changed on GitHub.
        [, $trouble] = hour_key($settings, $bot);
        note_trouble($settings['data'], $bot, $trouble);
        $said = $trouble ? '<p role="alert">' . e(TROUBLE[$trouble]) . '</p>'
            : "<p>Reports from Janitor become issues in $issues. " . e($bot['name']) . ' writes them, not you. The contact and the picture stay here.</p>';
        $let = $trouble === 'install' ? '<p>Choose “Only select repositories” there and then only ' . $repo . '.</p><div class="do"><a class="button main" href="' . e($bot['address']) . '/installations/new">Let it in</a>' : '<div class="do">';
        show('GitHub', "$top<h1>GitHub</h1>$said$let" . button('disconnect', 'Disconnect', $token) . '</div>');
    }
    if (!function_exists('openssl_sign')) {
        show('GitHub', "$top<h1>GitHub</h1><p>A bot needs the PHP extension “openssl”. Switch it on in the settings of your web space.</p>");
    }
    // Only this page sends a form to GitHub, and GitHub wants to know from where.
    header(str_replace("form-action 'self'", "form-action 'self' https://github.com", POLICY));
    header('Referrer-Policy: strict-origin');
    $inbox = "https://{$_SERVER['HTTP_HOST']}{$_SERVER['SCRIPT_NAME']}";
    $wish = json_encode([
        'name' => 'Janitor Issue Bot',
        'description' => 'Files the reports that people send from Janitor without a GitHub account.',
        'url' => "https://github.com/{$settings['repo']}",
        'hook_attributes' => ['url' => $inbox, 'active' => false],
        'redirect_url' => $inbox,
        'setup_url' => "$inbox?github",
        'public' => false,
        'default_permissions' => ['issues' => 'write'],
    ], JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
    show('Make a bot', "$top<h1>Make a bot</h1><p>A bot of your own then writes every new report as a public issue in $issues, under its name and not under yours. The contact and the picture stay here, and so does every report that was promised to stay private.</p>"
        . '<ol><li>Sign in to GitHub in this browser first. Then click the button, and on GitHub agree to the name or change it.</li><li>GitHub then asks where the bot may write. Choose “Only select repositories” and only ' . $repo . '.</li></ol>'
        . '<p class="small">The bot can do nothing but issues. Its key goes straight from GitHub to this server.</p>'
        . '<form method="post" action="' . NEW_BOT . '?state=' . state($token) . '"><input type="hidden" name="manifest" value="' . e($wish) . '"><button class="main">Make the bot on GitHub</button></form>');
}

/** The owner has just agreed on GitHub, which now hands over the key of the bot. That works only once. */
function adopt(array $settings, string $token): never
{
    $code = given($_GET, 'code');
    if (!hash_equals(state($token), given($_GET, 'state')) || !preg_match('/^[\w-]{1,200}$/D', $code)) {
        message('Nothing was done', 'This did not begin with a click in this inbox. Open the page “GitHub” and begin there.', 403);
    }
    [$status, $made] = ask_github($settings, '', "/app-manifests/$code/conversions", []);
    ['client_id' => $id, 'pem' => $key, 'html_url' => $address] = $made + ['client_id' => null, 'pem' => null, 'html_url' => null];
    if ($status !== 201 || !is_string($id) || !is_string($key) || !is_string($address) || !preg_match('~^https://github\.com/apps/[\w-]+$~D', $address)) {
        message('No bot yet', 'GitHub did not hand over the bot. Open the page “GitHub” and try again.', 502);
    }
    $name = is_string($made['name'] ?? null) ? $made['name'] : 'The bot';
    $bot = json_encode(['id' => $id, 'key' => $key, 'address' => $address, 'name' => $name], JSON_THROW_ON_ERROR);
    locked($settings['data'], fn () => save("{$settings['data']}/github.json", $bot));
    header("Location: $address/installations/new", true, 303);
    exit;
}

function show_list(string $data, string $box, string $token): never
{
    $rows = '';
    foreach (ids("$data/$box") as $id) {
        $report = report($data, $id);
        if ($report) {
            $also = ($report['picture'] ? ', with a picture' : '') . ($report['contact'] === '' ? '' : ', wants an answer');
            $rows .= '<li><a href="inbox.php?id=' . e($id) . '"><b>' . e($report['title'] === '' ? 'No title' : $report['title']) . '</b><span class="small">'
                . 'Report ' . (int) $report['number'] . ', ' . gmdate('Y-m-d H:i', (int) $id) . " UTC$also</span></a></li>";
        }
    }
    $name = $box === 'inbox' ? 'Inbox' : 'Archive';
    $trouble = bot($data)['trouble'] ?? null;
    show("$name of Janitor", top($data, $box, $token) . "<h1>$name</h1>"
        . ($trouble ? '<p role="alert">' . e(TROUBLE[$trouble]) . ' <a href="inbox.php?github">Look at the bot</a></p>' : '')
        . '<p class="small">After ' . DAYS . ' days a report is deleted by itself.</p>'
        . ($rows ? "<ul>$rows</ul>" : '<p>Nothing here.</p>'));
}

function main(): never
{
    $post = ($_SERVER['REQUEST_METHOD'] ?? '') === 'POST';
    if (!is_encrypted()) {
        message('Not over an open line', 'Open this page with https:// at the beginning of its address.', 403);
    }
    // Browsers say where a form was sent from. Another page has nothing to send here.
    if ($post && ($_SERVER['HTTP_SEC_FETCH_SITE'] ?? 'same-origin') !== 'same-origin') {
        message('Not from there', 'This came from another page, so nothing was done.', 403);
    }
    $settings = settings();
    if (is_string($settings)) {
        message('Not ready yet', $settings, 503);
    }
    if (!has_password($settings)) {
        choose_password($post);
    }
    $data = $settings['data'];
    prepare_session($data);
    if (!signed_in($settings)) {
        sign_in($settings, $post);
    }
    $token = $_SESSION['token'];
    if ($post) {
        // Already signed in, for example in another tab.
        if (given($_POST, 'do') === 'signin') {
            go();
        }
        if (!hash_equals($token, given($_POST, 'token'))) {
            message('Nothing was done', 'This page was too old. Open the inbox again and repeat it.', 403);
        }
        match (given($_POST, 'do')) {
            'disconnect' => disconnect($data),
            default => change($data),
        };
    }
    // Pictures come at the same time as the page, and only one of them can hold the session.
    session_write_close();
    if (given($_GET, 'picture') !== '') {
        send_picture($data, given($_GET, 'picture'));
    }
    if (isset($_GET['code'])) {
        adopt($settings, $token);
    }
    if (isset($_GET['github'])) {
        register_shutdown_function(file_issues_afterwards(...), $settings, true);
        show_github($settings, $token);
    }
    locked($data, fn () => sweep($data));
    register_shutdown_function(file_issues_afterwards(...), $settings, true);
    if (given($_GET, 'id') !== '') {
        show_report($settings, given($_GET, 'id'), $token);
    }
    show_list($data, given($_GET, 'box') === 'archive' ? 'archive' : 'inbox', $token);
}

try {
    main();
} catch (Throwable) {
    message('That did not work', 'Something is wrong with the server or its storage. Try again later.', 500);
}
