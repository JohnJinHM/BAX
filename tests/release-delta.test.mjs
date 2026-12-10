import test from 'node:test';
import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { gunzipSync } from 'node:zlib';
import { makePatch } from '../scripts/release-delta.mjs';

test('shifted binary data is copied from the installed executable', () => {
  const base = randomBytes(512 * 1024);
  const target = Buffer.concat([Buffer.from('NSIS'), base, Buffer.from('end')]);
  const patch = makePatch(base, target);
  assert.ok(patch.length < base.length / 8);
  const data = gunzipSync(patch);
  const parts = [];
  assert.equal(data.subarray(0, 4).toString(), 'BXD1');
  for (let i = 4; i < data.length;) {
    const op = data[i++], len = data.readUInt32LE(i); i += 4;
    if (op === 0) { parts.push(data.subarray(i, i + len)); i += len; }
    else { assert.equal(op, 1); const pos = data.readUInt32LE(i); i += 4; parts.push(base.subarray(pos, pos + len)); }
  }
  assert.deepEqual(Buffer.concat(parts), target);
});
