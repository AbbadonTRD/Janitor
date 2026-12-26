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

    // How many issues the bot writes in a day at most, for all apps together. apps.php says in which repositories.
    'issues_per_day' => 30,

    // How many reports of one sender become issues in a day by themselves. More of them wait for a click in the inbox.
    'public_per_sender' => 3,
];
