import assert from 'node:assert/strict';
import { loadTs } from './load-ts.mjs';
import test from 'node:test';

const moduleFrom = file => loadTs('../src/main/' + file);
const { treemap, teamColumns } = await moduleFrom('treemap-layout.ts');
const { unitScatter, returnLine, scoreLogTicks } = await moduleFrom('unit-scatter.ts');

test('unit scatter counts each deployment in the filtered mean and merges exact overlaps', () => {
  const sample = (cost, destructionScore, refunded=false) => ({cost, destructionScore, refunded});
  const player = (id, team, name, count, refunded, scoredDeployments) => ({
    id, team, units:[{unitName:name, count, refunded, scoredDeployments}],
  });
  const players = [player(1,'alpha','A',4,1,[sample(100,0),sample(100,0,true),sample(null,400)]),
    player(2,'bravo','B',2,0,[sample(100,0),sample(0,200)])];
  const all = unitScatter(players, () => true, true, true);
  assert.deepEqual([all.eligible,all.plotted,all.average], [6,4,50]);
  assert.deepEqual([all.totalScore, all.totalCost, all.returnRate], [200, 300, 2/3]);
  assert.deepEqual(all.points.map(p=>[p.cost,p.score,p.count,p.team]), [[0,200,1,'bravo'],[100,0,3,'mixed']]);
  const filtered = unitScatter(players, unit => unit.unitName === 'A', false, true);
  assert.deepEqual([filtered.eligible,filtered.plotted,filtered.average], [3,1,0]);
  assert.equal(filtered.returnRate,0);
  assert.equal(unitScatter([player(3,'alpha','C',1,0,[sample(0,100)])], () => true, true, false).returnRate,null);
  assert.equal(unitScatter(players, () => false, true, false).average,null);
  const positive = unitScatter(players, () => true, true, false);
  assert.deepEqual([positive.plotted,positive.excludedZero,positive.missing,positive.totalCost], [1,3,2,0]);
  assert.equal([...positive.points[0].units.values()][0].playerId,2);
  const mixed = player(3,'alpha','C',3,1,[sample(80,0),sample(30,20),sample(50,300,true)]);
  const paid = unitScatter([mixed], () => true, false, false);
  assert.deepEqual([paid.plotted,paid.excludedZero,paid.missing,paid.returnRate], [1,1,0,20/30]);
});

test('report colors follow the complete roster and prioritize the local player across perspectives', async () => {
  const { reportPlayerSlots } = await moduleFrom('../shared/report-player-colors.ts');
  const roster = [
    {id:12,team:'bravo'},{id:9,team:'alpha'},{id:5,team:'bravo'},
    {id:7,team:'alpha'},{id:4,team:'bravo'},{id:99,team:'spectators'},
  ];
  const slots = reportPlayerSlots(roster,5,'alpha');
  assert.deepEqual([...slots], [[4,'ally1'],[5,'self'],[7,'enemy1'],[9,'enemy2'],[12,'ally2']]);
  assert.deepEqual(reportPlayerSlots(roster.toReversed(),5,'bravo'),slots);
  assert.equal(reportPlayerSlots(roster,null,'bravo').get(5),'ally2');
  assert.equal(reportPlayerSlots(roster,null,null).get(5),'enemy2');
});

test('replay and report share player slots even with extra players, a different observer or no report', async () => {
  const { reportPalette, reportPlayerDefaults } = await moduleFrom('../shared/report-player-colors.ts');
  const roster = [{id:6,team:'alpha'},{id:7,team:'bravo'},{id:12,team:'bravo'}];
  const scene = [{id:1,team:'bravo'}, ...roster.toReversed()];
  const teams = {alpha:'#111111',bravo:'#222222'};
  const custom = {self:'#999999',...reportPlayerDefaults};
  const palette = reportPalette(roster,7,'alpha',custom,teams);
  const report = palette.stylesFor(roster), replay = palette.stylesFor(scene);
  for (const [id,style] of report) assert.deepEqual(replay.get(id),style);
  assert.equal(replay.get(1).color,custom.ally2);
  assert.equal(replay.get(7).label,'本机');
  const standard = reportPalette(roster,7,'alpha',null,teams).stylesFor(scene);
  assert.deepEqual(standard.get(7),{role:'self',label:'Bravo',color:teams.bravo});
  const offline = reportPalette([],null,'bravo',custom,teams).stylesFor(scene);
  assert.equal(offline.get(1).color,custom.ally1);
  assert.equal(offline.get(6).color,custom.enemy1);
  assert.ok([...offline.values()].every(p=>p.role!=='self'));
});

test('log scale includes the origin and draws the return ratio in original point units', () => {
  assert.deepEqual(scoreLogTicks(0),[0,1]);
  assert.deepEqual(scoreLogTicks(495),[0,1,5,10,50,100,500]);
  assert.deepEqual(returnLine(0.5,300,false), [[0,0],[300,150]]);
  for (const slope of [0,0.5,2]) {
    const coords = returnLine(slope,300,true);
    assert.deepEqual(coords[0],[0,0]);
    assert.deepEqual(coords.at(-1),[Math.log10(301),Math.log10(1+300*slope)]);
    for (const [x,y] of coords) assert.ok(Math.abs(10**y-1 - slope*(10**x-1)) < 1e-10);
  }
});
const { babyBusStats, playerAverages, preferredModels, leadingPreference, calibratedAxes, combatAxes, preferenceAxes,
  axisRatio, referenceValue, writeRadarAxis, upgradeRadarBaselines, calibratedPercentiles,
  overviewSections } = await moduleFrom('../shared/player-analysis.ts');

function driverFight(matchId, ratingBefore, teammate, overrides = {}) {
  return {
    matchId, start: matchId, mode: 'ranked', team: 'alpha', won: true, isDraw: false,
    roster: [
      { id: 11, team: 'alpha', ratingBefore },
      { id: 12, team: 'alpha', ratingBefore: teammate },
      { id: 13, team: 'alpha', ratingBefore: 2450 },
      { id: 21, team: 'bravo', ratingBefore: 1100 },
      { id: 31, team: 'spectators', ratingBefore: 900 },
    ],
    ...overrides,
  };
}

test('Baby Bus Driver compares unrounded pre-match ELO per player, counting a match only once', () => {
  const fights = [
    driverFight(1, 2500, 2000, { ratingDelta: -12, playedTogether: false }),
    driverFight(2, 2490, 2000, { ratingDelta: 20 }),
    driverFight(3, 2490, 1990.1),
    driverFight(4, 3000, 2000, { won: false }), // two teammates at least 500 below
    driverFight(5, 2500.1, 2000.1, { ratingDelta: 0 }),
  ];
  const expected = { eligible: 5, qualifying: 3, wins: 2, losses: 1 };
  assert.deepEqual(babyBusStats(fights, 11), { recent: expected, all: expected });
  assert.deepEqual(babyBusStats(fights, 12).all, { eligible: 5, qualifying: 0, wins: 0, losses: 0 });
});

test('Baby Bus Driver separates missing evidence from zero and undecided games from losses', () => {
  const positive = driverFight(1, 2500, 2000, { isDraw: true, won: false });
  positive.roster[2].ratingBefore = null;
  const noTeam = driverFight(2, 2500, 2100);
  noTeam.roster[2].team = null;
  const incomplete = [
    noTeam, driverFight(3, null, 1500), driverFight(4, 2500, null),
    driverFight(5, 2500, 1900, { team: 'spectators' }),
    driverFight(6, 2500, 1900, { mode: 'custom' }),
    driverFight(7, 2500, 1900, { mode: 'pve' }),
    driverFight(8, 2500, 1900, { roster: [] }),
  ];
  assert.deepEqual(babyBusStats(incomplete, 11).all, { eligible: 0, qualifying: 0, wins: 0, losses: 0 });
  const fights = [...incomplete, positive, driverFight(9, 2500, 2000, { won: null }), driverFight(10, 2500, 2001)];
  assert.deepEqual(babyBusStats(fights, 11).all, { eligible: 3, qualifying: 2, wins: 0, losses: 0 });
});

test('Baby Bus Driver ignores zero IDs but counts a real teammate with zero ELO', () => {
  const fights = [driverFight(1, 2500, 2100), driverFight(2, 2500, 2100), driverFight(3, 2500, 0)];
  fights[0].roster.push({ id: 0, team: 'alpha', ratingBefore: 1000 });
  fights[1].roster.push({ id: 0, team: 'alpha', ratingBefore: null });
  assert.deepEqual(babyBusStats(fights, 11).all, { eligible: 3, qualifying: 1, wins: 1, losses: 0 });
});

test('Baby Bus Driver takes the newest 20 distinct ranked games before dropping missing ratings', () => {
  const fights = Array.from({ length: 19 }, (_, i) => driverFight(i + 2, 2500, 2100));
  fights.push(driverFight(999, 2500, 1800, { start: 1, won: false }), driverFight(21, 2500, null),
    driverFight(22, 2500, 1500, { mode: 'custom' }), driverFight(23, 2500, 1500, { team: 'spectators' }));
  fights[0].roster[1].ratingBefore = 2000;
  fights.push(fights[0]);
  assert.deepEqual(babyBusStats(fights, 11), {
    recent: { eligible: 19, qualifying: 1, wins: 1, losses: 0 },
    all: { eligible: 20, qualifying: 2, wins: 1, losses: 1 },
  });
});

test('team rankings show ten units and player rankings still show five', () => {
  const top = Array.from({ length: 12 }, (_, id) => ({
    unit: { id, name: `Unit ${id}` }, games: id + 1, score: 100 - id,
  }));
  const ranking = { samples: 20, totalScore: 1134, top };
  const [deployed, opening] = overviewSections(ranking, ranking, 10);
  assert.deepEqual(deployed.top.map(row => row.unit.id), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
  assert.deepEqual(opening.top.map(row => row.unit.id), [11, 10, 9, 8, 7, 6, 5, 4, 3, 2]);
  assert.deepEqual(overviewSections(ranking, ranking).map(section => section.top.length), [5, 5]);
});

test('auto-calibration interpolates percentiles and preserves the reversed survival axis', () => {
  const survival = combatAxes.find(axis => axis.key === 'lossPer45');
  const draft = calibratedPercentiles(survival, [100, 200, 300, 400, 500]);
  assert.deepEqual([draft.low, draft.median, draft.base], [140, 300, 460]);
  assert.ok(axisRatio(draft, 140) > axisRatio(draft, 460));
  assert.equal(calibratedPercentiles(survival, [100]), null);
  assert.equal(calibratedPercentiles(survival, [100, 100, 100]), null);
  const settings = {};
  writeRadarAxis(settings, survival, draft);
  const stored = calibratedAxes([survival], settings)[0];
  assert.deepEqual([stored.low, stored.median, stored.base], [140, 300, 460]);
});

test('treemap partitions wide and narrow plots with exact, disjoint tile areas', () => {
  const items = [21, 7, 1, 4, 0, 6].map(value => ({value}));
  for (const [width,height] of [[770,300],[170,320]]) {
    const boxes = treemap(items,width,height);
    assert.equal(boxes.length,5);
    for (const [i, {item,rect:r}] of boxes.entries()) {
      assert.ok(Math.abs(r.width*r.height - width*height*item.value/39) < 1e-7);
      for (const {rect:b} of boxes.slice(i+1)) {
        assert.ok(Math.min(r.x+r.width,b.x+b.width) - Math.max(r.x,b.x) < 1e-8 ||
          Math.min(r.y+r.height,b.y+b.height) - Math.max(r.y,b.y) < 1e-8);
      }
    }
  }
});

test('team columns keep the perspective team left even on a narrow plot or with a smaller score', () => {
  const sides = [{id:'bravo',value:12},{id:'alpha',value:36}];
  for (const width of [180,900]) {
    const [own,opponent] = teamColumns(sides,width,300);
    assert.equal(own.item.id,'bravo');
    assert.deepEqual(own.rect,{x:0,y:0,width:width/4,height:300});
    assert.deepEqual(opponent.rect,{x:width/4,y:0,width:3*width/4,height:300});
  }
  assert.deepEqual(teamColumns([{value:0}],200,100),[]);
});

test('radars average each player-game rate and omit ineligible games', () => {
  const model = {id:5,name:'Scout',class:'recon'};
  const a = {mode:'ranked',team:'alpha', durationSecs:900, performance:{kills:8,destructionScore:1750,lossScore:800,losses:2,objectives:1,spawnedScore:3000},
    composition:[{class:'recon',count:2,value:90},{class:'supply',count:2,value:200}],opening:[],deployedUnits:[model],modelValues:{5:90}};
  const b = {...a,team:'bravo',durationSecs:1800,performance:{kills:4,destructionScore:850,lossScore:0,losses:0,objectives:3,spawnedScore:10200},
    composition:[{class:'infantry',count:8,value:60}],opening:[model],modelValues:{5:60}};
  const fights = [...Array(20).fill({...a,mode:'custom'}), {...b,mode:'pve'}, {...a,mode:'unknown'}, a,b,{...a,team:'spectators'}, {...a,composition:[],opening:null,deployedUnits:[],modelValues:null}];
  const result = playerAverages(fights);
  assert.equal(result.games,2);
  assert.deepEqual(result.combat,[3262.5,2,1200,270]);
  assert.equal(result.destructionGames,2);
  assert.equal(result.lossGames,2);
  const missingLoss=playerAverages([b,{...a,performance:{...a.performance,lossScore:null}},{...b,durationSecs:0}]);
  assert.deepEqual([missingLoss.lossGames,missingLoss.combat[2]],[1,0]);
  const unknown = {...a,performance:{...a.performance,destructionScore:null}};
  const zero = {...a,performance:{...a.performance,kills:0,destructionScore:0}};
  const score = playerAverages([a,unknown,zero]);
  assert.deepEqual([score.games,score.destructionGames,score.combat[0]], [3,2,2625]);
  assert.equal(playerAverages([unknown]).combat[0],null);
  for (const durationSecs of [0,-1,null,899]) {
    const result = playerAverages([a,{...b,durationSecs}]);
    assert.deepEqual([result.destructionGames,result.lossGames,result.combat[0],result.combat[2]], [1,1,5250,2400]);
  }
  const short = playerAverages([{...b,durationSecs:899}]);
  assert.deepEqual([short.games,short.destructionGames,short.lossGames,short.efficiencyGames,short.preferenceGames],[1,0,0,1,1]);
  assert.deepEqual(short.combat.slice(0,3),[null,3,null]);
  assert.equal(playerAverages([{...a,durationSecs:2700}]).combat[0],1750);
  assert.equal(result.efficiencyGames,2);
  const missing = {...a,performance:{...a.performance,spawnedScore:null}};
  const partial = playerAverages([a,missing,{...b,durationSecs:0}]);
  assert.equal(partial.games,3);
  assert.equal(partial.efficiencyGames,1);
  assert.equal(partial.combat[3],200);
  assert.equal(playerAverages([missing]).combat[3],null);
  assert.equal(playerAverages([{...a,performance:{...a.performance,spawnedScore:0}}]).combat[3],0);
  assert.deepEqual(result.preferences,[50,50,0,0,0,0,0,0]);
  assert.equal(preferredModels(fights,true).samples,2);
  assert.equal(preferredModels(fights,true).top[0].games,1);
  assert.equal(preferredModels(fights,false).top[0].games,2);
});

test('radar weights gross value, excludes transport and skips unknown values', () => {
  const fight = {mode:'ranked',team:'alpha',performance:null,
    composition:[{class:'jet',count:1,value:300},{class:'infantry',count:6,value:100},{class:'transport',count:9,value:900}]};
  const unknown={...fight,composition:[{class:'jet',count:40,value:null}]};
  const result=playerAverages([fight,unknown]);
  assert.equal(result.preferenceGames,1);
  assert.deepEqual(result.preferences,[0,25,0,0,0,0,0,75]);
});

test('model details merge variants without mutating source records or losing timing', async () => {
  const { deploymentModels } = await moduleFrom('deployment-models.ts');
  const first = {unitId:5,unitName:'Scout',variantKey:'one',count:2,kills:1,dead:1,refunded:0,
    deployedScore:80,lossValue:40,value:80,damage:36.5,transferred:1,firstSpawnSecs:null,lastSpawnSecs:null,
    metrics:{supply:17,buildings:1,airdropped:0}};
  const other = {...first, variantKey:'two',count:1,refunded:1,firstSpawnSecs:0,lastSpawnSecs:73};
  const rows = deploymentModels([first,other,{...other,unitName:'Scout B'}]);
  assert.equal(rows.size,2);
  const merged = [...rows.values()][0];
  assert.deepEqual([merged.count,merged.kills,merged.refunded,merged.deployedScore,merged.damage,merged.metrics.supply], [3,2,1,160,73,34]);
  assert.equal(merged.lossValue,80);
  assert.equal(merged.firstSpawnSecs,0);
  assert.equal(merged.lastSpawnSecs,73);
  assert.equal(first.metrics.supply,17);
});

test('composition and deployment detail use the same scoped units, including untimed full-match rows', async () => {
  const { scopeDeployments, deploymentModels } = await moduleFrom('deployment-models.ts');
  const tank = {unitId:1, unitName:'Tank', class:'tank', count:2, deployedScore:100, lossValue:50, damage:7};
  const players = [{id:1, units:[tank, {...tank,class:'other'}]}, {id:2, units:[]}];
  const match = unit => unit.class === 'tank';
  const whole = scopeDeployments(players, null, match);
  assert.deepEqual(whole[0].composition, [{class:'tank', value:100, lossValue:50, damage:7, count:2}]);
  const sortie = {player:1, class:'tank', unitId:1, unitName:'Tank', cost:50, kills:1, damage:2, refunded:false,
    transferRecipients:[2], lastController:1, spawnSecs:30, deathSecs:80, metrics:{supply:10}};
  const scoped = scopeDeployments(players, [sortie, {...sortie, refunded:true, damage:3}], match);
  assert.deepEqual(scoped[0].composition, [{class:'tank', value:100, lossValue:50, damage:5, count:2}]);
  assert.deepEqual(scoped[1].composition, []);
  const [detail] = deploymentModels(scoped[0].units).values();
  assert.deepEqual([detail.value, detail.refunded, detail.transferred, detail.damage, detail.metrics.supply], [50,1,2,5,20]);
  assert.deepEqual(scopeDeployments(players, [], match)[0].units, []);
});

test('effectiveness uses calibrated ranges while preferences keep independent reference shares', () => {
  assert.deepEqual(combatAxes.map(a=>[a.low,a.base]),[[3360.378101614809,8705],[1.0,4.5],[3525,8702.20588235294],[199.09448818897638,305.7284220209258]]);
  assert.ok(preferenceAxes.every(axis => axis.low >= 0 && axis.median >= axis.low && axis.median < axis.base));
  const infantry = preferenceAxes.find(axis => axis.key === 'infantry');
  assert.ok(infantry.low > 0);
  assert.equal(axisRatio(infantry,infantry.low),0);
  assert.equal(referenceValue(calibratedAxes([infantry],{'infantry.valueReference':0})[0]),infantry.median);
  assert.deepEqual(combatAxes.map(referenceValue),[5876.230128690386,2.2283720930232653,6130.184010152285,247.1240661756352]);
  assert.deepEqual(preferenceAxes.map(referenceValue),preferenceAxes.map(a=>a.median));
  for(const axis of combatAxes) {
    if (axis.lowerIsBetter) {
      assert.equal(axisRatio(axis,axis.low),1);
      assert.equal(axisRatio(axis,axis.median),0.5);
      assert.equal(axisRatio(axis,axis.base),0);
      assert.equal(axisRatio(axis,axis.base+100),0);
      assert.ok(axisRatio(axis,axis.low-100)>1);
      for (const median of [axis.low,axis.base]) assert.equal(axisRatio({...axis,median},median),.5);
      continue;
    }
    assert.equal(axisRatio(axis,axis.low-1),0);
    assert.equal(axisRatio(axis,axis.low),0);
    assert.equal(axisRatio(axis,referenceValue(axis)),.5);
    assert.equal(axisRatio(axis,axis.base),1);
    assert.ok(Math.abs(axisRatio(axis,axis.base+(axis.base-axis.median))-1.5) < 1e-12);
  }
  const saved = {kills:48.25,'kills.low':5,'kills.high':45,'destructionScore.reference':3200,'objectives.low':6,'survival.high':101,
    'efficiency.high':Infinity,recon:15.5,jet:0};
  const calibrated = calibratedAxes(combatAxes,saved);
  assert.deepEqual(calibrated.map(a=>[a.low,a.base]),combatAxes.map(a=>[a.low,a.base]));
  assert.equal(referenceValue(calibrated[0]),combatAxes[0].median);
  assert.equal(calibratedAxes(combatAxes,{...saved, "destructionPer45.low":500, "destructionPer45.reference":2000, "destructionPer45.high":9500})[0].median,2000);
  const recon = preferenceAxes[0];
  assert.deepEqual([recon.low, recon.median, recon.base], [4.89690198622153, 11.58972355293363, 17.94029415598852]);
  assert.equal(referenceValue(calibratedAxes(preferenceAxes,saved)[0]),recon.median);
  const custom = calibratedAxes(preferenceAxes,{'recon.valueReference':recon.low})[0];
  assert.equal(referenceValue(custom),recon.low);
  assert.equal(custom.base,recon.base);
  assert.equal(axisRatio(custom,custom.base),1);

});

test('all eight preference references share a radius and player values follow both halves of the scale', () => {
  const near = (a,b) => assert.ok(Math.abs(a-b) < 1e-12, `${a} != ${b}`);
  for (const axis of preferenceAxes) {
    const {low, median, base} = axis;
    assert.equal(axisRatio(axis,median),0.5);
    if (low < median) {
      assert.equal(axisRatio(axis,low),0);
      near(axisRatio(axis,(low+median)/2),0.25);
    }
    near(axisRatio(axis,(median+base)/2),0.75);
    assert.equal(axisRatio(axis,base),1);
    near(axisRatio(axis,base+(base-median)),1.5);
  }
  const [recon] = preferenceAxes;
  for (const reference of [recon.low, 10, recon.base]) {
    const [custom] = calibratedAxes([recon],{'recon.valueReference':reference});
    assert.equal(axisRatio(custom,reference),0.5);
    assert.ok(axisRatio(custom,reference-1) < 0.5);
    assert.ok(axisRatio(custom,reference+1) > 0.5);
    assert.ok(Number.isFinite(axisRatio(custom,100)));
  }
});

test('independent reference and high values round-trip and apply to the preference badge', () => {
  const settings = { other: 7 };
  const recon = preferenceAxes[0];
  writeRadarAxis(settings, recon, { ...recon, median: 12, base: 21 });
  const custom = calibratedAxes(preferenceAxes, settings);
  assert.deepEqual([custom[0].median, custom[0].base], [12,21]);
  assert.equal(leadingPreference({games:1, percents:{recon:21}}, custom), null);
  assert.equal(leadingPreference({games:1, percents:{recon:22}}, custom).threshold, 21);
  const kills = combatAxes[0];
  writeRadarAxis(settings, kills, { ...kills, base: kills.base+500 });
  assert.equal(calibratedAxes([kills], settings)[0].median, kills.median);
  writeRadarAxis(settings, kills, { ...kills, low:5, median:29, base:55 });
  assert.equal(calibratedAxes([kills], settings)[0].median, 29);
  writeRadarAxis(settings, recon, recon);
  writeRadarAxis(settings, kills, kills);
  assert.deepEqual(settings, {other:7});
});

test('untouched installations and stored old defaults inherit the current calibration field by field', () => {
  const defaults = [...combatAxes, ...preferenceAxes];
  const legacy = {
    'kills.low':10, 'kills.high':50, 'objectives.low':1, 'objectives.high':3,
    'survival.low':30, 'survival.high':70, 'efficiency.low':200, 'efficiency.high':340,
    'recon.valueReference':12.195121951219512, 'infantry.valueReference':15.5477,
    'ifv.valueReference':2.9499, 'tank.valueReference':11.6152, 'artillery.valueReference':5.8257,
    'airDefense.valueReference':10.0321, 'helicopter.valueReference':9.2865, 'jet.valueReference':22.7790,
  };
  for (const settings of [{}, legacy]) {
    assert.deepEqual(calibratedAxes(defaults, upgradeRadarBaselines(settings)), defaults);
  }
  const mixed = { ...legacy, 'kills.high':65, 'recon.valueReference':14, recon:33 };
  const updated = upgradeRadarBaselines(mixed);
  assert.deepEqual(updated, {calibrationVersion:3, 'kills.low':10, 'kills.high':65, 'survival.low':30, 'survival.high':70, 'recon.valueReference':14, recon:33});
  assert.equal(calibratedAxes(combatAxes, updated)[0].low, combatAxes[0].low);
  assert.equal(calibratedAxes(preferenceAxes, updated)[0].base, preferenceAxes[0].base);
  assert.equal(mixed['kills.low'], 10);
});

test('valid legacy overrides outside the new range survive upgrade and unrelated saves', () => {
  const legacy = {'recon.valueReference':20, 'tank.valueReference':2, 'kills.high':15, 'efficiency.low':330};
  const saved = upgradeRadarBaselines(legacy);
  const axes = [...combatAxes, ...preferenceAxes];
  const effective = calibratedAxes(axes, saved);
  const ranges = Object.fromEntries(effective.map(a => [a.key, [a.low,a.median,a.base]]));
  assert.deepEqual(ranges.recon, [preferenceAxes[0].low,20,22.86665379991257]);
  assert.deepEqual(ranges.tank, [0,2,preferenceAxes.find(a=>a.key==='tank').base]);
  assert.deepEqual(ranges.destructionPer45, [combatAxes[0].low,combatAxes[0].median,combatAxes[0].base]);
  assert.deepEqual(ranges.efficiency, [330,335,340]);
  for (const [i, axis] of axes.entries()) writeRadarAxis(saved, axis, effective[i]);
  assert.deepEqual(calibratedAxes(axes, upgradeRadarBaselines(JSON.parse(JSON.stringify(saved)))), effective);
  for (const axis of axes) writeRadarAxis(saved, axis, axis);
  assert.deepEqual(saved, {calibrationVersion:3, 'kills.high':15});
});

test('15-minute calibration updates inherited values and preserves an explicit reference below the new low', () => {
  const [kill,,loss] = combatAxes;
  const saved = {calibrationVersion:2,'destructionPer45.low':2972.940978077572,'destructionPer45.reference':5691.176470588235,
    'destructionPer45.high':8674.642460170433,'lossPer45.reference':3300};
  const upgraded = upgradeRadarBaselines(saved);
  assert.deepEqual(calibratedAxes([kill],upgraded),[kill]);
  const [custom] = calibratedAxes([loss],upgraded);
  assert.deepEqual([custom.low,custom.median,custom.base],[3145,3300,loss.base]);
  assert.deepEqual(upgradeRadarBaselines(upgraded),upgraded);
});

test('each of the twelve custom lows persists, resets independently, and can equal a previous default', () => {
  const axes = [...combatAxes, ...preferenceAxes];
  const settings = upgradeRadarBaselines({});
  const custom = axes.map(a => ({...a, low:a.key === 'efficiency' ? 200 : a.low + 0.25}));
  custom.forEach((draft,i) => writeRadarAxis(settings, axes[i], draft));
  const reopened = upgradeRadarBaselines(JSON.parse(JSON.stringify(settings)));
  assert.deepEqual(calibratedAxes(axes, reopened), custom);
  assert.ok(custom.every(a => axisRatio(a, a.low) === (a.lowerIsBetter ? 1 : 0)));
  writeRadarAxis(reopened, axes[4], axes[4]);
  assert.equal(reopened['recon.valueLow'], undefined);
  assert.deepEqual(calibratedAxes(axes, reopened), custom.with(4, axes[4]));
  const recon = axes[4];
  writeRadarAxis(reopened, recon, {...recon, median:12.195121951219512});
  assert.equal(calibratedAxes([recon], upgradeRadarBaselines(reopened))[0].median, 12.195121951219512);
});

test('only shares strictly above their default high qualify, with ties resolved in axis order', () => {
  const [recon, infantry, ifv] = preferenceAxes;
  const top = percents => leadingPreference({games:1, percents});
  for (const axis of preferenceAxes) {
    assert.equal(top({[axis.key]:axis.base - 0.0001}),null);
    assert.equal(top({[axis.key]:axis.base}),null);
    assert.equal(top({[axis.key]:axis.base + 0.0001}).symbol,axis.symbol);
  }
  assert.equal(top({recon:recon.base*1.5, infantry:infantry.base*1.5}).symbol,recon.symbol);
  assert.equal(top({recon:recon.base*1.1, ifv:ifv.base*1.8}).symbol,ifv.symbol);
  assert.equal(leadingPreference({games:0,percents:{recon:99}}),null);
});

test('model preferences rank gross value across the latest 20 ranked games and preserve opening frequency', () => {
  const units = Array.from({length:7}, (_,id)=>({id,name:String(id),class:'recon'}));
  const a = {mode:'ranked',team:'alpha',deployedUnits:units,modelValues:Object.fromEntries(units.map(u=>[u.id,100-u.id])),opening:[units[6],units[6]]};
  const b = {...a,deployedUnits:[units[6]],modelValues:{6:900},opening:[units[6]]};
  const missing = {...a,modelValues:null,opening:null};
  const fights = [{...b,mode:'custom'},a,b,...Array(17).fill(missing),{...a,modelValues:{},opening:[]},
    {...a,modelValues:{5:10000}}];
  const full = preferredModels(fights,false);
  assert.equal(full.samples,3);
  assert.deepEqual(full.top.map(x=>x.unit.id),[6,0,1,2,3]);
  assert.equal(full.top[0].score,994);
  assert.equal(full.totalScore,1579);
  const opening = preferredModels(fights,true);
  assert.equal(opening.samples,3);
  assert.equal(opening.top[0].games,2);
});
