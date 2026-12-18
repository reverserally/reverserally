// Write the signed update feed for one platform's hosted package.
// Run with node update-feed.cjs --help. No packages required.
//
// The feed is {"signed": STRING, "signatures": [{"key", "signature"}]}. Each
// signature is Ed25519 over the UTF-8 bytes of `signed`, which is the JSON
// release description games parse after verifying it. Games embed the public
// key; `key` is that raw 32-byte key in base64, so a later key can sign beside it.
'use strict';
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

const PLATFORMS = new Set(['windows-x64', 'linux-x64']);
// Games refuse larger feeds; keep room for the signature envelope.
const MAX_NOTES = 16 * 1024;
const SPKI_PREFIX = Buffer.from('302a300506032b6570032100', 'hex');

function rawPublicKey(key) {
  const der = crypto.createPublicKey(key).export({ format: 'der', type: 'spki' });
  if (der.length !== 44 || !der.subarray(0, 12).equals(SPKI_PREFIX)) {
    throw new Error('Expected an Ed25519 public key.');
  }
  return der.subarray(12);
}

// Games trust every PEM public key in the file.
function trustedKeys(text) {
  const blocks = text.match(/-----BEGIN PUBLIC KEY-----[\s\S]*?-----END PUBLIC KEY-----/g) ?? [];
  if (!blocks.length) throw new Error('No trusted public key.');
  return blocks.map(rawPublicKey);
}

function sha256File(path) {
  const hash = crypto.createHash('sha256');
  const descriptor = fs.openSync(path, 'r');
  const buffer = Buffer.alloc(1 << 20);
  let bytes = 0;
  try {
    for (let read; (read = fs.readSync(descriptor, buffer, 0, buffer.length, null)) > 0;) {
      hash.update(buffer.subarray(0, read));
      bytes += read;
    }
  } finally {
    fs.closeSync(descriptor);
  }
  return { bytes, sha256: hash.digest('hex') };
}

// Notes are shown as plain text. Long notes end with an ellipsis.
function trimNotes(text) {
  let notes = text.replace(/\r\n?/g, '\n').trim();
  if (Buffer.byteLength(notes) > MAX_NOTES) {
    while (Buffer.byteLength(notes) > MAX_NOTES - 3) notes = notes.slice(0, -1);
    notes = `${notes.trimEnd()}…`;
  }
  return notes;
}

function verifyChecksum(checksum, sha256, zip) {
  // sha256sum uses a space for text mode and '*' for binary mode on Windows.
  const entry = checksum.replace(/\r?\n$/, '');
  if (entry !== `${sha256}  ${zip}` && entry !== `${sha256} *${zip}`) {
    throw new Error(`Expected a single matching SHA-256 entry for ${zip}`);
  }
}

function feed({ tag, sha, platform, url, archive, checksum, notes, privateKey, publicKey }) {
  const version = /^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/.exec(tag ?? '')?.[1];
  if (!version) throw new Error('Expected a vMAJOR.MINOR.PATCH tag.');
  if (!/^[0-9a-f]{40}$/.test(sha ?? '')) throw new Error('Expected a full commit SHA.');
  if (!PLATFORMS.has(platform)) throw new Error(`Unknown platform ${platform}.`);
  const parsed = new URL(url);
  // Games accept plain http only from this machine, for local update rehearsals.
  const loopback = parsed.protocol === 'http:' && ['127.0.0.1', 'localhost'].includes(parsed.hostname);
  if ((parsed.protocol !== 'https:' && !loopback) || parsed.username || parsed.password || parsed.hash) {
    throw new Error('The download URL must be an absolute https URL.');
  }
  const key = crypto.createPrivateKey(privateKey);
  if (key.asymmetricKeyType !== 'ed25519') throw new Error('The signing key must be Ed25519.');
  const raw = rawPublicKey(key);
  if (!trustedKeys(publicKey).some((trusted) => trusted.equals(raw))) {
    throw new Error('The signing key does not match resources/update-feed.pub, which games trust.');
  }
  const { bytes, sha256 } = sha256File(archive);
  if (checksum !== undefined) verifyChecksum(checksum, sha256, path.basename(archive));
  const signed = JSON.stringify({
    schema: 1, platform, version, commit: sha, url: parsed.href, bytes, sha256,
    notes: trimNotes(notes),
  });
  const signature = crypto.sign(null, Buffer.from(signed, 'utf8'), key);
  return `${JSON.stringify({
    signed,
    signatures: [{ key: raw.toString('base64'), signature: signature.toString('base64') }],
  }, null, 2)}\n`;
}

function main(argv, env) {
  const options = {};
  for (let i = 0; i < argv.length; i += 2) {
    const name = argv[i];
    if (name === '--help') {
      console.log('node update-feed.cjs --tag TAG --sha SHA --platform PLATFORM --url URL '
        + '--archive ZIP [--checksum SHA256_FILE] --notes FILE --public-key PEM --out NEW_FILE\n'
        + 'Reads the Ed25519 PKCS#8 private key from UPDATE_FEED_SIGNING_KEY.');
      return;
    }
    if (!/^--[a-z-]+$/.test(name) || argv[i + 1] === undefined) {
      throw new Error(`Unexpected argument ${name}; use --help.`);
    }
    options[name.slice(2)] = argv[i + 1];
  }
  for (const name of ['tag', 'sha', 'platform', 'url', 'archive', 'notes', 'public-key', 'out']) {
    if (!options[name]) throw new Error(`Missing --${name}.`);
  }
  if (!env.UPDATE_FEED_SIGNING_KEY) throw new Error('Set UPDATE_FEED_SIGNING_KEY.');
  const text = feed({
    tag: options.tag, sha: options.sha, platform: options.platform, url: options.url,
    archive: options.archive, notes: fs.readFileSync(options.notes, 'utf8'),
    checksum: options.checksum === undefined ? undefined : fs.readFileSync(options.checksum, 'utf8'),
    privateKey: env.UPDATE_FEED_SIGNING_KEY,
    publicKey: fs.readFileSync(options['public-key'], 'utf8'),
  });
  fs.writeFileSync(options.out, text, { flag: 'wx' });
}

module.exports = { feed, trimNotes, MAX_NOTES, verifyChecksum };

if (require.main === module) {
  try {
    main(process.argv.slice(2), process.env);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
