// Run with node --test .github/scripts/release.test.cjs. No packages required.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { test } = require('node:test');
const sha = 'a'.repeat(40);
const crypto = require('node:crypto');
const { feed, trimNotes, MAX_NOTES } = require('./update-feed.cjs');

function signingKeys() {
  const { privateKey, publicKey } = crypto.generateKeyPairSync('ed25519');
  return {
    privateKey: privateKey.export({ format: 'pem', type: 'pkcs8' }),
    publicKey: publicKey.export({ format: 'pem', type: 'spki' }),
  };
}

function verifyFeed(text, publicKey) {
  const envelope = JSON.parse(text);
  assert.deepEqual(Object.keys(envelope), ['signed', 'signatures']);
  assert.equal(envelope.signatures.length, 1);
  const [{ key, signature }] = envelope.signatures;
  const raw = crypto.createPublicKey(publicKey).export({ format: 'der', type: 'spki' }).subarray(12);
  assert.equal(key, raw.toString('base64'));
  assert.ok(crypto.verify(null, Buffer.from(envelope.signed, 'utf8'),
    crypto.createPublicKey(publicKey), Buffer.from(signature, 'base64')));
  return JSON.parse(envelope.signed);
}

test('update feed signs the release description games verify', (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'update-feed-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const archive = path.join(root, 'package.zip');
  fs.writeFileSync(archive, 'payload');
  const keys = signingKeys();
  const options = {
    tag: 'v1.0.0', sha, platform: 'windows-x64',
    url: 'https://downloads.example.org/prefix/v1.0.0/reverserally-v1.0.0-windows-x64.zip',
    archive, notes: '\r\nFaster menus.\r\n\r\nFixed pits.\r\n', ...keys,
  };
  const text = feed(options);
  assert.equal(feed(options), text, 'Ed25519 signatures are deterministic');
  // A rotation lists the next key beside the current one.
  assert.equal(feed({ ...options, publicKey: signingKeys().publicKey + keys.publicKey }), text);
  assert.deepEqual(verifyFeed(text, keys.publicKey), {
    schema: 1, platform: 'windows-x64', version: '1.0.0', commit: sha, url: options.url,
    bytes: 7, sha256: crypto.createHash('sha256').update('payload').digest('hex'),
    notes: 'Faster menus.\n\nFixed pits.',
  });
  // Release candidates sort before their release for the updater.
  assert.equal(JSON.parse(JSON.parse(feed({ ...options, tag: 'v1.0.0-rc.1' })).signed).version, '1.0.0-rc.1');
  // Local rehearsals serve the package from this machine.
  const local = 'http://127.0.0.1:8123/v1.0.0/reverserally-v1.0.0-windows-x64.zip';
  assert.equal(JSON.parse(JSON.parse(feed({ ...options, url: local })).signed).url, local);
  for (const [change, message] of [
    [{ url: 'http://downloads.example.org/x.zip' }, /https URL/],
    [{ url: 'http://127.0.0.2/x.zip' }, /https URL/],
    [{ url: 'downloads.example.org/x.zip' }, /Invalid URL/],
    [{ platform: 'macos-arm64' }, /Unknown platform/],
    [{ tag: 'release-5' }, /vMAJOR/],
    [{ sha: sha.slice(0, 7) }, /commit SHA/],
    [{ publicKey: signingKeys().publicKey }, /does not match/],
    [{ publicKey: 'none' }, /No trusted public key/],
    [{ privateKey: crypto.generateKeyPairSync('ec', { namedCurve: 'P-256' })
      .privateKey.export({ format: 'pem', type: 'pkcs8' }) }, /Ed25519/],
  ]) {
    assert.throws(() => feed({ ...options, ...change }), message);
  }
});

test('long release notes end with an ellipsis within the feed limit', () => {
  const notes = trimNotes('ä'.repeat(MAX_NOTES));
  assert.ok(Buffer.byteLength(notes) <= MAX_NOTES);
  assert.ok(notes.endsWith('…'));
  assert.equal(trimNotes('  short  '), 'short');
});

test('the committed trusted key is an Ed25519 public key', () => {
  const text = fs.readFileSync(path.join(__dirname, '../../resources/update-feed.pub'), 'utf8');
  assert.equal(crypto.createPublicKey(text).asymmetricKeyType, 'ed25519');
});

const { checkRelease, verify } = require('./release.cjs');
const tag = 'v1.0.0';
const repo = 'reverserally/reverserally';
const current = { sha, head: sha, cargo: '1.0.0', tag, releases: [] };
const draft = { tag_name: tag, draft: true, target_commitish: sha };
const published = { ...draft, draft: false };

test('only stable main can create a release or recover its own draft and feeds', () => {
  assert.equal(checkRelease(current), 'new');
  assert.equal(checkRelease({ ...current, releases: [draft] }), 'draft');
  assert.equal(checkRelease({ ...current, target: sha, releases: [published] }), 'published');
  assert.equal(checkRelease({ ...current, tag: 'v2.0.0', cargo: '2.0.0', releases: [published] }), 'new');
  for (const change of [
    { head: 'b'.repeat(40) }, { target: 'b'.repeat(40) }, { cargo: '1.0.0-dev' },
    { tag: 'v1.0.0-rc.1' }, { tag: 'v01.0.0' }, { releases: [published] },
    { releases: [{ ...draft, target_commitish: 'other' }] },
    { target: sha, releases: [{ ...draft, target_commitish: 'b'.repeat(40) }] },
    { releases: [{ ...draft, prerelease: true }] }, { releases: [draft, draft] },
    { releases: [{ tag_name: 'v1.10.0' }] },
  ]) assert.throws(() => checkRelease({ ...current, ...change }));
});

test('feed recovery verifies the public ZIP, platform, source and permanent URL', (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'public-feed-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const file = path.join(dir, 'game.zip');
  const archive = Buffer.from('public bytes');
  fs.writeFileSync(file, archive);
  const keys = signingKeys();
  const platform = 'linux-x64';
  const url = 'https://github.com/' + repo + '/releases/download/v1.0.0/reverserally-v1.0.0-linux-x64.zip';
  const envelope = feed({ ...keys, tag, sha, platform, url, archive: file, notes: 'Play' });
  const zip = path.basename(url);
  const hash = crypto.createHash('sha256').update(archive).digest('hex');
  const checksum = `${hash}  ${zip}\n`;
  const expected = { platform, tag, repo, sha, archive, publicKey: keys.publicKey, envelope, checksum };
  for (const entry of [checksum, `${hash} *${zip}\n`, `${hash} *${zip}\r\n`]) {
    verify({ ...expected, checksum: entry });
  }
  for (const entry of [
    '', checksum + checksum, checksum + '\n', `${hash}  other.zip\n`, `${hash} *./${zip}\n`,
    `${'0'.repeat(64)}  ${zip}\n`, `${hash} ?${zip}\n`, `${hash} ${zip}\n`,
  ]) assert.throws(() => verify({ ...expected, checksum: entry }), /single matching SHA-256/);
  for (const change of [
    { sha: 'b'.repeat(40) }, { publicKey: signingKeys().publicKey }, { tag: 'v1.0.1' },
    { platform: 'windows-x64' }, { repo: 'other/repo' }, { envelope: envelope.replace('Play', 'Fake') },
    { archive: Buffer.from('public byteS') }, { archive: Buffer.alloc(0) },
  ]) assert.throws(() => verify({ ...expected, ...change }));
});
