<?php
// Portmanteau sharing relay: holds encrypted files for a while so two people can exchange
// them by link. It never has the key (that stays in the part of the link after "#", which
// browsers do not send), so it cannot read anything it stores. See docs/sharing-server.md.
//
// Setup: put this file and the web app in one folder, copy relay-config.example.php to
// relay-config.php and set a key there. Without a key nothing new can be shared.

declare(strict_types=1);

const DEFAULT_MAX_FILE = 25 * 1024 * 1024;
const DEFAULT_MAX_TOTAL = 500 * 1024 * 1024;
const MAX_REPLIES = 20;
const MAX_DAYS = 90;
const MAX_NOTE = 4096;

$config = is_file(__DIR__ . '/relay-config.php') ? require __DIR__ . '/relay-config.php' : [];
$createKey = (string) ($config['key'] ?? '');
$dataDir = rtrim((string) ($config['data_dir'] ?? __DIR__ . '/relay-data'), '/');
$maxFile = (int) ($config['max_file'] ?? DEFAULT_MAX_FILE);
$maxTotal = (int) ($config['max_total'] ?? DEFAULT_MAX_TOTAL);

// The desktop app calls from its own address, so any origin may ask. What is protected is
// protected by keys the caller has to send, never by cookies.
header('Access-Control-Allow-Origin: *');
header('Access-Control-Allow-Headers: Content-Type, X-Share-Key, X-Owner-Token');
header('Access-Control-Allow-Methods: GET, POST, OPTIONS');
header('Cache-Control: no-store');
header('X-Content-Type-Options: nosniff');

if (($_SERVER['REQUEST_METHOD'] ?? '') === 'OPTIONS') {
    http_response_code(204);
    exit;
}

function answer(array $data, int $status = 200): never
{
    http_response_code($status);
    header('Content-Type: application/json');
    echo json_encode($data);
    exit;
}

function refuse(int $status, string $error): never
{
    answer(['error' => $error], $status);
}

function send_file(string $path): never
{
    if (!is_file($path)) {
        refuse(404, 'gone');
    }
    header('Content-Type: application/octet-stream');
    header('Content-Length: ' . filesize($path));
    readfile($path);
    exit;
}

/** The request body, whole or not at all. */
function body(int $max): string
{
    $said = (int) ($_SERVER['CONTENT_LENGTH'] ?? 0);
    if ($said > $max) {
        refuse(413, 'too large');
    }
    $data = (string) file_get_contents('php://input', false, null, 0, $max + 1);
    if (strlen($data) > $max) {
        refuse(413, 'too large');
    }
    // A host whose post_max_size is smaller than the file hands over only part of it.
    if ($data === '' || ($said > 0 && strlen($data) !== $said)) {
        refuse(413, 'the server did not receive the whole file');
    }
    return $data;
}

/** Removes one share's folder: only the files this script writes there. */
function remove_share(string $folder): void
{
    foreach (glob($folder . '/{meta.json,share.bin,reply-*.bin,note-owner.bin,note-guest.bin}', GLOB_BRACE) ?: [] as $file) {
        unlink($file);
    }
    @rmdir($folder);
}

function read_meta(string $folder): ?array
{
    $meta = is_file("$folder/meta.json") ? json_decode((string) file_get_contents("$folder/meta.json"), true) : null;
    return is_array($meta) ? $meta : null;
}

/** Throws out what has expired and says how much room the rest takes. */
function sweep(string $dataDir): int
{
    $used = 0;
    foreach (glob("$dataDir/*", GLOB_ONLYDIR) ?: [] as $folder) {
        $meta = read_meta($folder);
        if ($meta === null || ($meta['expires'] ?? 0) < time()) {
            remove_share($folder);
            continue;
        }
        foreach (glob("$folder/*.bin") ?: [] as $file) {
            $used += filesize($file);
        }
    }
    return $used;
}

function replies(string $folder): array
{
    $found = [];
    foreach (glob("$folder/reply-*.bin") ?: [] as $file) {
        if (preg_match('/reply-(\d+)\.bin$/', $file, $m)) {
            $found[] = ['n' => (int) $m[1], 'time' => filemtime($file), 'size' => filesize($file)];
        }
    }
    usort($found, fn($a, $b) => $a['n'] <=> $b['n']);
    return $found;
}

$action = (string) ($_GET['a'] ?? '');
$posting = ($_SERVER['REQUEST_METHOD'] ?? '') === 'POST';

if (!is_dir($dataDir)) {
    if (!mkdir($dataDir, 0700, true) && !is_dir($dataDir)) {
        refuse(500, 'the server cannot write its data folder');
    }
    // Keeps Apache from handing out the files directly. They are encrypted either way.
    file_put_contents("$dataDir/.htaccess", "Require all denied\n");
}

$mayCreate = $createKey !== '' && hash_equals($createKey, (string) ($_SERVER['HTTP_X_SHARE_KEY'] ?? ''));

if ($action === 'ping') {
    answer(['ok' => true, 'key' => $mayCreate, 'max_file' => $maxFile]);
}

if ($action === 'create' && $posting) {
    if (!$mayCreate) {
        refuse(403, 'wrong key');
    }
    $data = body($maxFile);
    if (sweep($dataDir) + strlen($data) > $maxTotal) {
        refuse(507, 'the sharing server is full');
    }
    $days = max(1, min(MAX_DAYS, (int) ($_GET['days'] ?? 30)));
    $id = bin2hex(random_bytes(16));
    $token = bin2hex(random_bytes(16));
    $expires = time() + $days * 86400;
    $folder = "$dataDir/$id";
    if (!mkdir($folder, 0700)
        || file_put_contents("$folder/share.bin", $data) !== strlen($data)
        || !file_put_contents("$folder/meta.json", json_encode(['token' => hash('sha256', $token), 'expires' => $expires]))) {
        remove_share($folder);
        refuse(500, 'the server could not save the file');
    }
    answer(['id' => $id, 'token' => $token, 'expires' => $expires]);
}

// Everything else is about one share.
$id = (string) ($_GET['id'] ?? '');
if (!preg_match('/^[a-f0-9]{32}$/', $id)) {
    refuse(400, 'bad request');
}
$folder = "$dataDir/$id";
$meta = read_meta($folder);
if ($meta === null || ($meta['expires'] ?? 0) < time()) {
    remove_share($folder);
    refuse(404, 'gone');
}

$isOwner = hash_equals((string) $meta['token'], hash('sha256', (string) ($_SERVER['HTTP_X_OWNER_TOKEN'] ?? '')));

// Anyone with the link: read the file, send something back.
if ($action === 'get' && !$posting) {
    send_file("$folder/share.bin");
}
if ($action === 'reply' && $posting) {
    $data = body($maxFile);
    $have = replies($folder);
    if (sweep($dataDir) + strlen($data) > $maxTotal) {
        refuse(507, 'the sharing server is full');
    }
    $n = $have ? end($have)['n'] + 1 : 1;
    // Only the latest few are kept: each one a person sends holds everything before it.
    foreach (array_slice($have, 0, max(0, count($have) - MAX_REPLIES + 1)) as $old) {
        unlink("$folder/reply-{$old['n']}.bin");
    }
    if (file_put_contents("$folder/reply-$n.bin", $data) !== strlen($data)) {
        refuse(500, 'the server could not save the file');
    }
    answer(['ok' => true]);
}

if ($action === 'info' && !$posting) {
    answer(['version' => (int) ($meta['version'] ?? 1), 'expires' => $meta['expires']]);
}
// Short "working on" notes, one for each side, each replacing the last.
if ($action === 'note') {
    $who = ($_GET['who'] ?? '') === 'owner' ? 'owner' : 'guest';
    $note = "$folder/note-$who.bin";
    if (!$posting) {
        if (!is_file($note)) {
            http_response_code(204);
            exit;
        }
        send_file($note);
    }
    if ($who === 'owner' && !$isOwner) {
        refuse(403, 'not yours');
    }
    $data = body(MAX_NOTE);
    if (file_put_contents($note, $data) !== strlen($data)) {
        refuse(500, 'the server could not save the note');
    }
    answer(['ok' => true]);
}

// Only the person who shared it.
if (!$isOwner) {
    refuse(403, 'not yours');
}
if ($action === 'update' && $posting) {
    $data = body($maxFile);
    if (sweep($dataDir) - (int) @filesize("$folder/share.bin") + strlen($data) > $maxTotal) {
        refuse(507, 'the sharing server is full');
    }
    $meta['version'] = (int) ($meta['version'] ?? 1) + 1;
    if (file_put_contents("$folder/share.bin", $data) !== strlen($data)
        || !file_put_contents("$folder/meta.json", json_encode($meta))) {
        refuse(500, 'the server could not save the file');
    }
    answer(['version' => $meta['version']]);
}
if ($action === 'replies' && !$posting) {
    answer(['replies' => replies($folder), 'expires' => $meta['expires']]);
}
if ($action === 'reply-get' && !$posting) {
    send_file("$folder/reply-" . (int) ($_GET['n'] ?? 0) . '.bin');
}
if ($action === 'delete' && $posting) {
    remove_share($folder);
    answer(['ok' => true]);
}
refuse(400, 'bad request');
