<?php
// The answer to everything that is not here. .htaccess leads to it, because some web servers leave out the headers of
// shared.php when they say so themselves.
declare(strict_types=1);
require __DIR__ . '/shared.php';

http_response_code(404);
header('Content-Type: text/plain; charset=utf-8');
exit('Nothing to see here.');
