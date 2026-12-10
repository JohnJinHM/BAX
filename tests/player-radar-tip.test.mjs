import test from 'node:test';
import assert from 'node:assert/strict';
import {loadTs} from './load-ts.mjs';
const { surpassedPercent, radarDetail, distributionCache } = loadTs('../src/shared/radar-tip.ts');
test('percentage is the share strictly surpassed, reversed for lower losses, and absent for missing samples', () => {
  assert.equal(surpassedPercent([1,2,2,4],2,false),25);
  assert.equal(surpassedPercent([1,2,2,4],2,true),25);
  assert.equal(surpassedPercent([1,2,4],1,true),200/3);
  assert.equal(surpassedPercent([],4,false),null);
  assert.equal(surpassedPercent([1],null,false),null);
  assert.equal(surpassedPercent([0,0,0],0,false),0);
});
test('each radar axis lays out population, mean and reference, range, then method', () => {
  assert.equal(radarDetail(25,'10','8','5','12','按场平均。'),
    '超过了 25% 的玩家（本机归档）\n\n场均 10 · 基准 8\n低值 5 · 高值 12\n\n计算方式：按场平均。');
  assert.match(radarDetail(null,'–','8','5','12','方法'),/^暂无可比较的样本/);
  assert.match(radarDetail(surpassedPercent(Array.from({length:200},(_,i)=>i),199),'','','','',''),/^超过了 99.5%/);
  assert.doesNotMatch(radarDetail(99.999,'','','','',''),/超过了 100%/);
});
test('two charts share a pending read, cache by archive revision and retry failed reads',async () => {
  let calls=0;
  const cache=distributionCache(async () => { if (++calls===2) throw Error('busy'); return {n:calls}; });
  const [a,b]=await Promise.all([cache('1'),cache('1')]); assert.equal(a,b); assert.equal(calls,1);
  await assert.rejects(cache('2')); assert.deepEqual(await cache('2'),{n:3});
});
