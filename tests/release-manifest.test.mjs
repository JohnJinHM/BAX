import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { releaseManifest } from '../scripts/release-manifest.mjs';

test('release manifest routes unified and legacy clients to one signed installer', async () => {
  const dir = await mkdtemp(path.join(tmpdir(), 'bax-release-'));
  try {
    await assert.rejects(releaseManifest(dir, '../bad'));
    const installer = path.join(dir, 'BAX_0.2.1_x64-setup.exe');
    await assert.rejects(releaseManifest(dir, '0.2.1'));
    await writeFile(installer, 'fixture');
    await assert.rejects(releaseManifest(dir, '0.2.1'));
    const signatureFor = (version) => Buffer.from(
      `untrusted comment: fixture\nAA==\ntrusted comment: timestamp:1\tfile:BAX_0.2.1_x64-setup.exe\tversion:${version}\nAA==`
    ).toString('base64');
    await writeFile(installer + '.sig', signatureFor('0.2.0'));
    await assert.rejects(releaseManifest(dir, '0.2.1'));
    await writeFile(installer + '.sig', signatureFor('0.2.1') + '\n');
    const manifest = await releaseManifest(dir, '0.2.1', '修复说明');
    assert.equal(manifest.notes, '修复说明');
    const target = manifest.platforms['windows-x86_64'];
    assert.equal(target.signature, signatureFor('0.2.1'));
    assert.equal(target.url, 'https://github.com/JohnJinHM/BAX/releases/download/v0.2.1/BAX_0.2.1_x64-setup.exe');
    for (const legacy of ['full', 'lite']) assert.deepEqual(manifest.platforms[`windows-x86_64-${legacy}`], target);
    assert.equal(manifest.deltaV1, undefined);
    const delta = { from: '0.2.0', size: 3, output: 100, signature: signatureFor('0.2.1') };
    await writeFile(path.join(dir, 'delta-v1.json'), JSON.stringify(delta));
    await assert.rejects(releaseManifest(dir, '0.2.1')); // missing patch
    await writeFile(installer + '.from-0.2.0.bxd', '123');
    const patched = await releaseManifest(dir, '0.2.1');
    assert.deepEqual(patched.deltaV1, delta);
    assert.deepEqual(patched.platforms, manifest.platforms);
    await writeFile(path.join(dir, 'delta-v1.json'), JSON.stringify({...delta, signature: signatureFor('0.2.0')}));
    await assert.rejects(releaseManifest(dir, '0.2.1'), /签名/);
    await writeFile(installer + '.sig', '');
    await assert.rejects(releaseManifest(dir, '0.2.1'));
  } finally { await rm(dir, { recursive: true, force: true }); }
});
