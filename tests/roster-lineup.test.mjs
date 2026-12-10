import test from "node:test";
import assert from "node:assert/strict";
import { effectScope, nextTick, ref } from "vue";
import { loadTs } from "./load-ts.mjs";
const { overlayItems, rosterGroups } = loadTs("../src/shared/roster.ts");
const { autoRosterLineup, projectRosterLineup, moveRosterRow, rosterLineupKey } = loadTs("../src/shared/roster-lineup.ts");
const { useLocalRosterLineup } = loadTs("../src/overlay/useLocalRosterLineup.ts");
const { useRosterEditor } = loadTs("../src/overlay/useRosterEditor.ts");
const { useTeammateMemory } = loadTs("../src/overlay/useTeammateMemory.ts");
const { useRosterLineupAdapter } = loadTs("../src/overlay/roster-lineup-adapter.ts");

const self = { id: 1, isSelf: true, name: "Self", logName: "Self", team: null };
const p = (id, logName, team = null) => ({ id, name: "Profile " + id, logName, team, profile: { rating: 2000 + id } });
const early = { matchId: 55, discoveredAt: 10, connection: "connected", phase: "loading", rosterKnown: false,
  players: [self, p(2, "Birch")], connectingNames: ["Self", "Birch", "Ash", "__proto__"],
  pendingNames: { Ash: "missing", ["__proto__"]: "searching" }, inferredTeammates: [2], inferredParties: [] };
const auto = m => overlayItems(m, rosterGroups(m));
const projection = (m, lineup, editing = false) => projectRosterLineup(m, auto(m), lineup, editing);
const row = (items, name) => items.find(i => i.kind === "player" && i.name === name);

test("remembered accounts join likely allies in future live rosters; official teams and spectators take precedence", () => {
  const m = { ...early, inferredTeammates: [], players: [self, p(6, "Ash"), p(7, "Oak", "spectators")] };
  const memory = new Set([6, 7, 100]);
  const rows = overlayItems(m, rosterGroups(m, memory));
  assert.equal(row(rows, "Profile 6").tone, "mine");
  assert.notEqual(row(rows, "Profile 7").tone, "mine");
  assert.equal(row(projectRosterLineup(m, rows, autoRosterLineup(), true, memory), "Profile 6").tone, "mine");
  const official = { ...m, rosterKnown: true, selfTeam: "alpha", players: [{...self, team:"alpha"}, p(6, "Ash", "bravo")] };
  assert.equal(row(overlayItems(official, rosterGroups(official, memory)), "Profile 6").tone, "enemy");
});

test("remember only submitted gestures, even moving an official teammate to its existing side", async () => {
  const m = { ...early, rosterKnown: true, selfTeam: "alpha", players: [{...self, team:"alpha"}, p(2,"Birch","alpha")] };
  const commits = [], rows = ref(auto(m));
  const editor = useRosterEditor(ref(m), ref("55:10"), rows, { applied: ref(autoRosterLineup()),
    commit: async (_key, _lineup, gestures) => commits.push(gestures) });
  const move = () => {editor.pick({detail:0},row(rows.value,"Profile 2")); editor.move("ally");};
  editor.begin(); move(); editor.close(); assert.equal(commits.length, 0);
  editor.begin(); move(); assert.equal(editor.dirty.value,true); await editor.submit();
  assert.deepEqual(commits[0].sides,{2:"ally"});
});

test("late identities are remembered once, only inside their originating match, and enemy moves forget", async () => {
  const scope = effectScope(), key = ref("55:10"), match = ref(early), owner = ref(1);
  const saved = new Set(), updates = [];
  const flush = async () => { await nextTick(); await new Promise(resolve => setImmediate(resolve)); };
  const memory = scope.run(() => useTeammateMemory(key, match, owner, async (_account, flags) => {
    for (const [id, ally] of Object.entries(flags)) ally ? saved.add(+id) : saved.delete(+id);
    if (Object.keys(flags).length) updates.push(flags);
    return [...saved];
  }, assert.fail));
  try {
    await memory.apply({sides:{}, names:{Ash:"ally"}});
    assert.equal(updates.length,0);
    match.value = { ...early, players:[...early.players, p(4,"ASH")] }; await flush();
    assert.deepEqual(updates,[{4:true}]); assert.deepEqual([...memory.remembered.value],[4]);
    await memory.apply({sides:{4:"enemy"},names:{Oak:"ally"}});
    key.value = "56:20"; match.value = {...early, players:[...early.players,p(8,"Oak")]}; await flush();
    assert.deepEqual(updates,[{4:true},{4:false}]); assert.equal(memory.remembered.value.size,0);
  } finally {scope.stop();}
});

test("another apply before the local account arrives preserves earlier moves; explicit reset cancels them", async (t) => {
  t.mock.method(loadTs("../src/shared/air.ts"), "useAir", () => ref(null));
  t.mock.method(loadTs("../src/shared/engine.ts"), "useSnapshot", () => ref(null));
  for (const reset of [false,true]) {
    const scope = effectScope(), owner = ref(null), stored = new Set();
    const adapter = scope.run(() => useRosterLineupAdapter(ref("55:10"), ref(early), owner, assert.fail, async (_owner, changes) => {
      for (const [id, ally] of Object.entries(changes)) if (ally) stored.add(+id);
      return [...stored];
    }));
    try {
      await adapter.commit("55:10", autoRosterLineup(), {sides:{2:"ally"}, names:{}});
      await adapter.commit("55:10", autoRosterLineup(), {sides:{}, names:{}}, reset);
      owner.value=1; await nextTick(); await new Promise(resolve => setImmediate(resolve));
      assert.deepEqual([...stored],reset ? [] : [2]);
    } finally {scope.stop();}
  }
});

test("idle rows retain automatic team inference; editing offers two real targets even with only pending names", () => {
  const items = auto(early);
  assert.equal(projectRosterLineup(early, items, autoRosterLineup(), false), items);
  const edit = projection(early, autoRosterLineup(), true);
  assert.deepEqual(edit.filter(i => i.kind === "head").map(i => [i.group.title, i.count]), [["我方", 1], ["敌方", 0], ["待分队", 3]]);
  assert.equal(row(edit, "Ash").key, row(items, "Ash").key);
});

test("a pending move carries its exact log nickname and transfers only to a unique matching log identity", () => {
  const a = moveRosterRow(early, autoRosterLineup(), row(auto(early), "Ash"), "enemy");
  const b = moveRosterRow(early, a, row(auto(early), "__proto__"), "ally");
  assert.deepEqual(b.names, { Ash: "enemy", ["__proto__"]: "ally" });
  assert.equal(row(projection(early, b), "Ash").pending, "missing");
  const m = { ...early, players: [self, p(2, "Birch"), p(3, "ASH"), { ...p(4, "Oak"), name: "Ash" }],
    pendingNames: { ["__proto__"]: "searching" } };
  assert.equal(row(projection(m, b), "Profile 3").tone, "enemy");
  assert.equal(row(projection(m, b), "Ash").tone, "waiting");
  const ambiguous = { ...m, players: [...m.players, p(5, "ash")] };
  assert.equal(row(projection(ambiguous, b), "Profile 3").tone, "waiting");
  assert.equal(row(projection(ambiguous, b), "Profile 5").tone, "waiting");
});

test("official sides remain defaults; own and spectator are immovable; an account explicitly moved back clears the old log override", () => {
  const m = { ...early, rosterKnown: true, selfTeam: "bravo", connectingNames: [], pendingNames: {},
    players: [{ ...self, team: "bravo" }, p(2, "Ash", "bravo"), p(3, "Yew", "alpha"), p(4, "Observer", "spectators")] };
  const l = { ...autoRosterLineup(), names: { Ash: "enemy", Observer: "enemy", Self: "enemy" } };
  const shown = projection(m, l);
  assert.deepEqual(shown.filter(i => i.kind === "head").map(i => [i.group.title, i.count]), [["我方", 1], ["敌方", 2], ["旁观者", 1]]);
  assert.equal(shown.find(i => i.kind === "head" && i.tone === "enemy").group.averageValue, 2002.5);
  for (const name of ["Self", "Profile 4"]) assert.equal(moveRosterRow(m, l, row(shown, name), "enemy"), l);
  const changed = moveRosterRow(m, l, row(shown, "Profile 2"), "ally");
  assert.equal(row(projection(m, changed), "Profile 2").tone, "mine");
  assert.equal(Object.hasOwn(changed.names, "Ash"), false);
  assert.deepEqual(changed.sides, {});
});

test("match keys scope committed lineups, including disconnection, spectator, post-match and replay/file boundaries", async () => {
  assert.equal(rosterLineupKey(early, false), "55:10");
  for (const m of [null, { ...early, connection: "reconnecting" }, { ...early, phase: "ended" }, { ...early, rosterKnown: true, selfTeam: "spectators" }]) {
    assert.equal(rosterLineupKey(m, false), "");
  }
  assert.equal(rosterLineupKey(early, true), "");
  const key = ref("55:10"), local = useLocalRosterLineup(key), draft = autoRosterLineup();
  draft.enemyCountry = "ru"; await local.commit(key.value, draft); draft.enemyCountry = "us";
  assert.equal(local.applied.value.enemyCountry, "ru");
  key.value = "55:11";
  assert.deepEqual(local.applied.value, autoRosterLineup());
  await assert.rejects(local.commit("55:10", draft));
  assert.deepEqual(local.applied.value, autoRosterLineup());
});

test("draft picks and mirror countries change only on submit; cancel and restore preserve committed inputs until applied", async () => {
  const key = ref("55:10"), adapter = useLocalRosterLineup(key), rows = ref(auto(early));
  const editor = useRosterEditor(ref(early), key, rows, adapter);
  editor.begin();
  editor.pick({ detail: 0 }, row(rows.value, "Ash")); editor.move("enemy");
  editor.country("ally", "ru"); editor.country("enemy", "ru");
  assert.deepEqual(editor.active.value, { sides: {}, names: { Ash: "enemy" }, allyCountry: "ru", enemyCountry: "ru" });
  assert.equal(editor.dirty.value, true); assert.deepEqual(adapter.applied.value, autoRosterLineup());
  editor.close(); assert.deepEqual(editor.active.value, autoRosterLineup());
  editor.begin(); editor.pick({ detail: 0 }, row(rows.value, "Ash")); editor.move("enemy"); await editor.submit();
  assert.equal(editor.editing.value, false); assert.deepEqual(adapter.applied.value.names, { Ash: "enemy" });
  editor.begin(); editor.reset(); assert.deepEqual(adapter.applied.value.names, { Ash: "enemy" });
  await editor.submit(); assert.deepEqual(adapter.applied.value, autoRosterLineup());
});

test("a failed submit keeps the draft; a reply for an old match cannot close a new edit", async () => {
  const key = ref("55:10"), rows = ref(auto(early)), applied = ref(autoRosterLineup());
  let reject, resolve;
  const editor = useRosterEditor(ref(early), key, rows, { applied, commit: () => new Promise((y, n) => { resolve = y; reject = n; }) });
  editor.begin(); editor.country("enemy", "us");
  const first = editor.submit();
  assert.equal(editor.busy.value, true); reject(new Error("offline")); await assert.rejects(first);
  assert.equal(editor.editing.value, true); assert.equal(editor.active.value.enemyCountry, "us");
  const second = editor.submit(); key.value = "66:12"; editor.begin(); resolve(); await second;
  assert.equal(editor.editing.value, true); assert.equal(editor.active.value.enemyCountry, null);
});

test("confirmation keeps explicit choices for review and saving never submits a lineup", async () => {
  const m = ref({...early, rosterKnown:true, selfTeam:"alpha", players:[{...self,team:"alpha"},p(2,"Birch","alpha"),p(3,"Ash","alpha"),p(4,"Oak","bravo")]});
  const key = ref("55:10"), saved = [], remembered = ref(new Set([3,99]));
  const {useMemoryPicker} = loadTs("../src/overlay/useMemoryPicker.ts");
  const picker = useMemoryPicker(key,m,remembered,async moves=>saved.push(moves));
  picker.open({sides:{}, names:{Birch:"ally"}});
  assert.equal(picker.checked(2),true); assert.equal(picker.checked(3),true);
  picker.toggle(3); assert.deepEqual(saved,[]);
  await picker.save(); assert.deepEqual(saved,[{sides:{2:"ally",3:"enemy"},names:{}}]);
  picker.open(); picker.toggle(2); key.value="another"; assert.equal(picker.opened.value,false);
});

test("a checkbox on a connecting nickname follows its account through confirmation", async () => {
  const {useMemoryPicker} = loadTs("../src/overlay/useMemoryPicker.ts");
  const m=ref(early), saved=[];
  const picker=useMemoryPicker(ref("55:10"),m,ref(new Set()),async moves=>saved.push(moves));
  picker.toggle("Ash"); assert.equal(picker.checked("Ash"),true);
  m.value={...early,rosterKnown:true,selfTeam:"alpha",players:[...early.players,p(7,"Ash","alpha")]};
  assert.equal(picker.checked(7),true); await picker.save();
  assert.deepEqual(saved,[{sides:{7:"ally"},names:{}}]);
  picker.toggle("Oak"); picker.toggle("Oak"); assert.deepEqual(picker.resolved.value.names,{});
});
