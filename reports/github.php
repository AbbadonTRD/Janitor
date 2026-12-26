<?php
// Lets a bot of its owner's own file reports as public issues, so that nobody needs a GitHub account and nobody's name
// stands above the words of a stranger. Opened on its own it does nothing.
declare(strict_types=1);

/** What stands between a report and GitHub, in words for its owner. */
const TROUBLE = [
    'bot' => 'GitHub does not know this bot any more. Disconnect it here and make a new one.',
    'install' => 'The bot may not write in the repository yet.',
    'rights' => 'The bot may not write issues there. It needs the permission “Issues: Read and write”.',
    'issues' => 'Issues are switched off in the settings of the repository.',
    'name' => 'The repository has another name now. Write it into apps.php.',
    'many' => 'So many reports came in today that the others wait until tomorrow.',
    'away' => 'GitHub cannot be reached right now. The reports stay here and are tried again.',
];
/** These are the same for every app. The others only stop the reports of one. */
const WHOLE = ['bot', 'many', 'away'];
/** So long nobody is asked again after GitHub could not be reached. The owner can still do it by opening the inbox. */
const PAUSE = 300;
/** That many letters of the words and of the details. GitHub takes 65536 in all. */
const ROOM = 30000;
/** A text in a frame has no line breaks of its own on GitHub. */
const LINE = 100;

/** The name of the bot and its key, once the owner has made one. */
function bot(string $data): ?array
{
    $kept = json_decode((string) @file_get_contents("$data/github.json"), true);
    return is_array($kept) && isset($kept['id'], $kept['key'], $kept['address']) ? $kept : null;
}

/** The status and what came with it. With something to send it is a POST. 0: nobody was there. 599: no answer to what went out. */
function ask_github(array $settings, string $key, string $path, ?array $send = null): array
{
    $curl = curl_init($settings['github'] . $path);
    curl_setopt_array($curl, [
        CURLOPT_RETURNTRANSFER => true,
        CURLOPT_CONNECTTIMEOUT => 5,
        CURLOPT_TIMEOUT => 10,
        CURLOPT_HTTPHEADER => ['Accept: application/vnd.github+json', 'Content-Type: application/json', 'User-Agent: Janitor', ...($key === '' ? [] : ["Authorization: Bearer $key"])],
    ] + ($send === null ? [] : [CURLOPT_POSTFIELDS => json_encode($send ?: new stdClass(), JSON_THROW_ON_ERROR)]));
    $answer = curl_exec($curl);
    if ($answer === false) {
        return [curl_getinfo($curl, CURLINFO_REQUEST_SIZE) > 0 ? 599 : 0, []];
    }
    return [curl_getinfo($curl, CURLINFO_RESPONSE_CODE), json_decode($answer, true) ?: []];
}

/** Shows for five minutes that this is the bot. Nothing if its key is no good. */
function signed(array $bot): ?string
{
    $part = fn (string $text): string => rtrim(strtr(base64_encode($text), '+/', '-_'), '=');
    // A clock that is a little fast would otherwise be refused.
    $claims = ['iat' => time() - 60, 'exp' => time() + 300, 'iss' => $bot['id']];
    $text = $part('{"alg":"RS256","typ":"JWT"}') . '.' . $part(json_encode($claims, JSON_THROW_ON_ERROR));
    $done = function_exists('openssl_sign') && @openssl_sign($text, $signature, $bot['key'], OPENSSL_ALGO_SHA256);
    return $done ? "$text." . $part($signature) : null;
}

/** A key for one hour that can do nothing but issues in this one repository, or else what is in the way. */
function hour_key(array $settings, array $bot, string $repo): array
{
    $signed = signed($bot);
    if ($signed === null) {
        return [null, 'bot'];
    }
    [$status, $found] = ask_github($settings, $signed, "/repos/$repo/installation");
    if ($status !== 200) {
        return [null, trouble($status, $found)];
    }
    $only = ['repositories' => [basename($repo)], 'permissions' => ['issues' => 'write']];
    [$status, $made] = ask_github($settings, $signed, '/app/installations/' . (int) ($found['id'] ?? 0) . '/access_tokens', $only);
    return match (true) {
        $status === 201 && is_string($made['token'] ?? null) => [$made['token'], null],
        $status === 422 => [null, 'rights'],
        default => [null, trouble($status, $made)],
    };
}

function trouble(int $status, array $answer): string
{
    $why = is_string($answer['message'] ?? null) ? $answer['message'] : '';
    return match (true) {
        $status === 401, $status === 404 && str_contains($why, 'Integration') => 'bot',
        $status === 403 && str_contains($why, 'not accessible') => 'rights',
        $status === 404 => 'install',
        $status === 301 => 'name',
        $status === 410 => 'issues',
        default => 'away',
    };
}

/** Breaks long lines at a space, so that nobody has to push the text sideways to read it. */
function folded(string $text): string
{
    return preg_replace('/(?=.{' . (LINE + 1) . '})(.{1,' . LINE . '})[ \t]+/u', "$1\n", $text) ?? $text;
}

/** What somebody wrote stays a text: no names are called, nothing becomes a link, and no picture is loaded. */
function framed(string $text): string
{
    preg_match('/^.{0,' . ROOM . '}/us', $text, $start);
    $text = $start[0] === $text ? $text : "$start[0]\n[shortened]";
    preg_match_all('/`+/', $text, $ticks);
    $frame = str_repeat('`', max(3, 1 + max([0, ...array_map('strlen', $ticks[0])])));
    return "{$frame}text\n$text\n$frame";
}

/** Everybody can read it. So neither the contact nor the picture go along, and nothing says where the inbox is. */
function issue(array $report, string $app): array
{
    preg_match('/^.{0,200}/us', $report['title'], $title);
    $details = plain($report['rest'], "\n\n### Technical details\n```\n", "\n```\n");
    $also = $report['picture'] ? ' It came with a picture that only the maker of ' . $app . ' sees.' : '';
    return [
        'title' => $title[0] === '' ? "Report {$report['number']}" : $title[0],
        'body' => implode("\n\n", [
            framed(folded(plain($report['text'], "### What happened\n", ''))),
            ...($details === '' ? [] : ["**Technical details**\n\n" . framed($details)]),
            "Report {$report['number']}, sent from $app by somebody without a GitHub account.$also",
        ]),
    ];
}

/** Whoever sent it was told that it becomes public. Everything else stays in the inbox, and so does what the owner put away or has not let through yet. */
function is_waiting(?array $report): bool
{
    return $report && $report['box'] === 'inbox' && ($report['public'] ?? false) === true && !isset($report['held']) && !isset($report['issue']);
}

/** The oldest first, with the app each one is from. */
function waiting(array $settings): array
{
    $waiting = [];
    foreach (array_reverse(ids("{$settings['data']}/inbox")) as $id) {
        $report = report($settings['data'], $id);
        $app = is_waiting($report) ? app($settings, $report) : null;
        if ($app && $app['repo'] !== null) {
            $waiting[$id] = $app;
        }
    }
    return $waiting;
}

/**
 * Files what is waiting. What does not work now is tried again next time.
 * Only one does it at a time. The others leave at once, so that a slow GitHub cannot use up all the places of the server.
 */
function file_issues(array $settings, bool $owner): void
{
    $data = $settings['data'];
    $seen = [];
    do {
        $bot = bot($data);
        if (!$bot || !$owner && ($bot['troubles'][''] ?? '') === 'away' && ($bot['since'] ?? 0) > time() - PAUSE) {
            return;
        }
        $lock = fopen("$data/github.lock", 'c');
        if (!$lock || !flock($lock, LOCK_EX | LOCK_NB)) {
            return;
        }
        $waiting = array_diff_key(waiting($settings), $seen);
        $stop = $waiting && !file_these($settings, $bot, $waiting);
        $seen += $waiting;
        flock($lock, LOCK_UN);
        fclose($lock);
        // Whoever came in the meantime found the lock taken and left it to this one.
    } while (!$stop && array_diff_key(waiting($settings), $seen));
}

/** One app after the other, so that a repository that is closed to the bot only stops its own reports. False: nothing works. */
function file_these(array $settings, array $bot, array $waiting): bool
{
    $apps = $troubles = [];
    foreach ($waiting as $id => $app) {
        $apps[$app['key']][] = $id;
    }
    foreach ($apps as $key => $ids) {
        $trouble = file_app($settings, $bot, $settings['apps'][$key], $ids);
        if (in_array($trouble, WHOLE, true)) {
            note_troubles($settings['data'], $bot, ['' => $trouble] + $troubles);
            return false;
        }
        $troubles[$key] = $trouble;
    }
    note_troubles($settings['data'], $bot, $troubles);
    return true;
}

/** What is in the way, if something is. */
function file_app(array $settings, array $bot, array $app, array $ids): ?string
{
    $data = $settings['data'];
    [$key, $trouble] = hour_key($settings, $bot, $app['repo']);
    if ($trouble) {
        return $trouble;
    }
    foreach ($ids as $id) {
        $report = claim($settings, $bot, $id);
        if ($report === 'many') {
            return 'many';
        }
        if (!$report) {
            continue;
        }
        [$status, $made] = ask_github($settings, $key, "/repos/{$app['repo']}/issues", issue($report, $app['name']));
        if ($status === 201) {
            settle($data, $id, (string) ($made['html_url'] ?? ''));
        } elseif ($status === 400 || $status === 422) {
            // One that GitHub does not like must not hold up all the others.
            settle($data, $id, 'refused');
        } else {
            // After an answer like that nobody knows if there is an issue now. Better none than two.
            settle($data, $id, $status >= 500 ? 'unclear' : null);
            return trouble($status, $made);
        }
    }
    return null;
}

/** Notes that this one is on its way before GitHub hears of it. Nothing if the owner has deleted it by now or stopped the bot. */
function claim(array $settings, array $bot, string $id): array|string|null
{
    $data = $settings['data'];
    return locked($data, function () use ($settings, $data, $bot, $id) {
        $report = report($data, $id);
        if (!is_waiting($report) || (bot($data)['id'] ?? null) !== $bot['id']) {
            return null;
        }
        // Nobody can flood the public list, however many reports come in.
        $counts = counts($data);
        if (($counts['issues'] ?? 0) >= $settings['issues_per_day']) {
            return 'many';
        }
        $counts['issues'] = ($counts['issues'] ?? 0) + 1;
        save("$data/counts.json", json_encode($counts, JSON_THROW_ON_ERROR));
        note_issue($report['folder'], 'unclear');
        return $report;
    });
}

/** What became of it: the address of the issue, `refused`, `unclear`, or nothing if it is still waiting. */
function settle(string $data, string $id, ?string $issue): void
{
    locked($data, function () use ($data, $id, $issue) {
        if ($issue === null || $issue === 'refused') {
            $counts = counts($data);
            $counts['issues'] = max(0, ($counts['issues'] ?? 0) - 1);
            save("$data/counts.json", json_encode($counts, JSON_THROW_ON_ERROR));
        }
        // It may have moved into the archive in the meantime, or be gone.
        $folder = report($data, $id)['folder'] ?? null;
        if ($folder) {
            note_issue($folder, $issue);
        }
    });
}

function note_issue(string $folder, ?string $issue): void
{
    $kept = json_decode(file_get_contents("$folder/report.json"), true, 512, JSON_THROW_ON_ERROR);
    unset($kept['issue']);
    save("$folder/report.json", json_encode(($issue === null ? [] : ['issue' => $issue]) + $kept, JSON_THROW_ON_ERROR));
}

/** `$found` has the short name of every app that was looked at, with its trouble or null. Trouble of the whole bot has no name. */
function note_troubles(string $data, array $bot, array $found): void
{
    // The key lies in the same file, so two at once must not get in each other's way.
    locked($data, function () use ($data, $bot, $found) {
        $kept = bot($data);
        if (!$kept || $kept['id'] !== $bot['id']) {
            return;
        }
        $before = $kept['troubles'] ?? [];
        $now = array_filter($found + array_diff_key($before, ['' => 0]));
        if (isset($now['']) || $now != $before) {
            save("$data/github.json", json_encode(['troubles' => $now, 'since' => time()] + $kept, JSON_THROW_ON_ERROR));
        }
    });
}

/** Its owner can give it another name on GitHub at any time. The bot as it is now, or else what is in the way. */
function look_at(array $settings, array $bot): array
{
    $signed = signed($bot);
    [$status, $now] = $signed === null ? [401, []] : ask_github($settings, $signed, '/app');
    if ($status !== 200) {
        return [$bot, trouble($status, $now)];
    }
    if (is_string($now['name'] ?? null) && is_address($now['html_url'] ?? null) && [$now['name'], $now['html_url']] !== [$bot['name'], $bot['address']]) {
        $bot = ['name' => $now['name'], 'address' => $now['html_url']] + $bot;
        locked($settings['data'], function () use ($settings, $bot) {
            $kept = bot($settings['data']);
            if ($kept && $kept['id'] === $bot['id']) {
                save("{$settings['data']}/github.json", json_encode(['name' => $bot['name'], 'address' => $bot['address']] + $kept, JSON_THROW_ON_ERROR));
            }
        });
    }
    return [$bot, null];
}

/** Where a bot lives on GitHub. */
function is_address(mixed $address): bool
{
    return is_string($address) && preg_match('~^https://github\.com/apps/[\w-]+$~D', $address) === 1;
}

/** Sends the page off, so that nobody has to wait for GitHub. Then the issues. */
function file_issues_afterwards(array $settings, bool $owner): void
{
    ignore_user_abort(true);
    foreach (['litespeed_finish_request', 'fastcgi_finish_request'] as $finish) {
        if (function_exists($finish)) {
            $finish();
            break;
        }
    }
    while (ob_get_level() && @ob_end_flush());
    flush();
    try {
        file_issues($settings, $owner);
    } catch (Throwable) {
        // The report is in the inbox, and the next visit tries again.
    }
}
