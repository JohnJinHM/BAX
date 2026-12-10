import { createHash } from 'node:crypto';
import { gzipSync } from 'node:zlib';
import { readFile, writeFile } from 'node:fs/promises';
import { join, basename } from 'node:path';
import { pathToFileURL } from 'node:url';

// Content-defined boundaries resynchronize after insertions and linker layout changes.
function* chunks(bytes) {
  let start = 0, roll = 0;
  for (let i = 0; i < bytes.length; ++i) {
    roll = (roll << 1) + Math.imul(bytes[i] + 1, 0x9e3779b1);
    const n = i + 1 - start;
    if (i + 1 === bytes.length || n >= 128 && (!(roll & 511) || n === 65536)) {
      yield [start, bytes.subarray(start, i + 1)];
      start = i + 1; roll = 0;
    }
  }
}
const hash = b => createHash('sha256').update(b).digest('hex');
export function makePatch(base, target) {
  const indices = new Map();
  for (const [offset, chunk] of chunks(base)) indices.set(hash(chunk), offset);
  const ops = [Buffer.from('BXD1')];
  for (const [, chunk] of chunks(target)) {
    const offset = indices.get(hash(chunk));
    const header = Buffer.alloc(offset === undefined ? 5 : 9);
    header.writeUInt32LE(chunk.length, 1);
    ops.push(header);
    if (offset === undefined) ops.push(chunk);
    else { header[0] = 1; header.writeUInt32LE(offset, 5); }
  }
  return gzipSync(Buffer.concat(ops));
}

// Produces a sidecar used by the release manifest only for a worthwhile patch.
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [from, basePath, targetPath, dir] = process.argv.slice(2);
  if (!/^\d+\.\d+\.\d+$/.test(from)) throw Error('invalid base version');
  const name = basename(targetPath);
  if (!/^BAX_\d+\.\d+\.\d+_x64-setup\.exe$/.test(name)) throw Error('invalid installer');
  const full = await readFile(join(dir, name));
  const target = await readFile(targetPath);
  const bytes = makePatch(await readFile(basePath), target);
  console.log(`Delta: ${bytes.length} bytes; full: ${full.length} bytes`);
  if (bytes.length <= full.length * 0.8 && target.length <= 256 * 1024 ** 2 && bytes.length <= 128 * 1024 ** 2) {
    await writeFile(join(dir, name + '.from-' + from + '.bxd'), bytes);
    const signature = (await readFile(targetPath + '.sig', 'utf8')).trim();
    await writeFile(join(dir, 'delta-v1.json'), JSON.stringify({from, size: bytes.length, output: target.length, signature}));
  }
}
