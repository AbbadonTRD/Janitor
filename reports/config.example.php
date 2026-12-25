<?php
// Copy this file to config.php and change the copy. README.md explains every line.
return [
    // Where the reports are kept. No browser may be able to open this folder, otherwise nothing works.
    'data' => dirname(__DIR__, 2) . '/janitor-reports',

    // Open inbox.php in the browser. It makes this line out of the password you choose.
    'password' => '',

    // How many reports are taken: from one sender in an hour, from everybody in a day, and how much is kept in all.
    'per_hour' => 10,
    'per_day' => 200,
    'megabytes' => 300,

    // Where the bot writes issues, once you have made one on the page “GitHub” of the inbox, and how many in a day at most.
    'repo' => 'AbbadonTRD/Janitor',
    'issues_per_day' => 30,
];
