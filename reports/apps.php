<?php
// The apps whose reports are taken here, and the repository where the bot files them.
// An app sends the short name on the left with every report. One that sends none counts as the first in the list.
// The bot also has to be let into every one of these repositories. README.md says how.
return [
    'janitor' => ['name' => 'Janitor', 'repo' => 'AbbadonTRD/Janitor'],
    'viebbook' => ['name' => 'viebBook', 'repo' => 'AbbadonTRD/viebBook-Updater-W11'],
    'jfp-1' => ['name' => 'JFP-1', 'repo' => 'AbbadonTRD/JFP-1'],
];
