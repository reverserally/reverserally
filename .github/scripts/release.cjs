'use strict';
const fs = require('node:fs');
const { execFileSync } = require('node:child_process');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const { verifyChecksum } = require('./update-feed.cjs');

function version(tag) {
  assert.match(tag, /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/);
  return tag.slice(1).split('.').map(BigInt);
}

function checkRelease({ tag, sha, head, cargo, target, releases }) {
  const current = version(tag);
  assert.match(sha, /^[a-f0-9]{40}$/);
  assert.equal(sha, head, 'main advanced. Dispatch a fresh run.');
  assert.equal(tag, 'v' + cargo, 'Cargo version does not match the stable tag');
  if (target) assert.equal(target, sha, 'Existing tag points at another commit');
  let state = 'new';
  for (const r of releases) {
    if (r.tag_name === tag) {
      assert(!r.prerelease, 'A prerelease already exists for this tag');
      assert.equal(state, 'new', 'Duplicate release');
      state = r.draft ? 'draft' : 'published';
      if (r.draft) {
        assert(['main', sha].includes(r.target_commitish), 'Wrong draft target');
      } else {
        assert.equal(target, sha, 'Published release has no matching tag');
      }
    } else if (!r.draft && !r.prerelease && /^v\d+\.\d+\.\d+$/.test(r.tag_name)) {
      const other = version(r.tag_name);
      const n = current.findIndex((v, i) => v !== other[i]);
      assert(n >= 0 && current[n] > other[n], 'Refusing to roll back a newer release');
    }
  }
  return state;
}

function verify({ platform, tag, sha, repo, archive, checksum, envelope, publicKey }) {
  const { signatures, signed } = JSON.parse(envelope);
  const bytes = Buffer.from(signed);
  const key = crypto.createPublicKey(publicKey);
  const raw = key.export({ format: 'der', type: 'spki' }).subarray(-32).toString('base64');
  assert(signatures.some(s => s.key === raw && crypto.verify(null, bytes, key,
    Buffer.from(s.signature, 'base64'))), 'Invalid release feed signature');
  const data = JSON.parse(signed);
  assert.equal(data.schema, 1);
  assert.equal(data.platform, platform);
  assert.equal(data.version, tag.slice(1));
  assert.equal(data.commit, sha);
  const zip = `reverserally-${tag}-${platform}.zip`;
  assert.equal(data.url, `https://github.com/${repo}/releases/download/${tag}/${zip}`);
  assert.equal(data.bytes, archive.length);
  assert.equal(data.sha256, crypto.createHash('sha256').update(archive).digest('hex'));
  verifyChecksum(checksum, data.sha256, zip);
}

module.exports = { checkRelease, verify };

if (require.main === module) {
  const { GH_REPO: repo, GITHUB_SHA: sha, RELEASE_TAG: tag } = process.env;
  const run = (command, ...args) => execFileSync(command, args, { encoding: 'utf8' }).trim();
  const api = (suffix, ...args) => JSON.parse(run('gh', 'api', 'repos/' + repo + '/' + suffix, ...args));
  version(tag);
  if (process.argv[2] === 'check') {
    assert.equal(process.env.GITHUB_REF, 'refs/heads/main');
    assert.equal(run('git', 'rev-parse', 'HEAD'), sha);
    const cargo = fs.readFileSync('Cargo.toml', 'utf8').match(/^version = "([^"]+)"$/m)[1];
    const tags = api('git/matching-refs/tags/' + tag);
    const target = tags.some(t => t.ref === 'refs/tags/' + tag)
      ? api('commits/' + encodeURIComponent('refs/tags/' + tag)).sha : null;
    const releases = api('releases?per_page=100', '--paginate', '--slurp').flat();
    console.log(checkRelease({ tag, sha, target, cargo, releases, head: api('commits/main').sha }));
  } else {
    assert.equal(process.argv[2], 'verify');
    const platform = process.argv[3];
    const archive = `public/reverserally-${tag}-${platform}.zip`;
    verify({ platform, tag, sha, repo,
      publicKey: fs.readFileSync('resources/update-feed.pub', 'utf8'),
      archive: fs.readFileSync(archive),
      checksum: fs.readFileSync(archive + '.sha256', 'utf8'),
      envelope: fs.readFileSync(`public/${platform}.json`, 'utf8'),
    });
  }
}
