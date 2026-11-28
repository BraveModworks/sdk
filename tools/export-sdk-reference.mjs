// Export only the licensed, reviewed public data from an exact Git revision.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

const [ref, destination] = process.argv.slice(2);
assert.ok(ref && destination, 'Usage: node tools/export-sdk-reference.mjs <ref> <new-directory>');
const git = (...args) => execFileSync('git', args, { maxBuffer: 1024 * 1024 });
const commit = git('rev-parse', '--verify', ref + '^{commit}').toString().trim();
assert.match(commit, /^[a-f0-9]{40}$/);
const contract = JSON.parse(git('show', commit + ':crates/sdk/docs/contract.json').toString('utf8'));
assert.equal(contract.schemaVersion, 1);
assert.match(contract.sourceFingerprint, /^[a-f0-9]{64}$/);
assert.ok(Array.isArray(contract.files) && contract.files.length <= 200);
const validPath = /^(?:schemas\/(?:LICENSE|[a-z0-9-]+\.schema\.json)|examples\/(?:LICENSE|[a-z0-9-]+\/[a-z0-9.-]+\.json))$/;
const names = new Set();
const files = contract.files.map(({ path, sha256 }) => {
  assert.match(path, validPath);
  assert.ok(!names.has(path) && !path.includes('..'));
  names.add(path);
  assert.match(sha256, /^[a-f0-9]{64}$/);
  const bytes = git('show', commit + ':' + path);
  const normalized = Buffer.from(new TextDecoder('utf-8', { fatal: true }).decode(bytes).replaceAll('\r\n', '\n'));
  assert.ok(normalized.length > 0 && normalized.length <= 65536);
  assert.equal(createHash('sha256').update(normalized).digest('hex'), sha256);
  if (path.endsWith('.json')) JSON.parse(normalized.toString('utf8'));
  return [path, normalized];
});
assert.ok(names.has('schemas/LICENSE') && names.has('examples/LICENSE'));
assert.ok(!existsSync(destination), 'Refusing to overwrite an existing snapshot');
mkdirSync(destination);
for (const [path, bytes] of files) {
  const target = resolve(destination, 'files', path);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, bytes);
}
writeFileSync(resolve(destination, 'contract.json'), JSON.stringify(contract, null, 2) + '\n');
writeFileSync(resolve(destination, 'provenance.json'), JSON.stringify({ commit, sourceFingerprint: contract.sourceFingerprint }, null, 2) + '\n');
console.log('Exported ' + files.length + ' verified public-data files.');