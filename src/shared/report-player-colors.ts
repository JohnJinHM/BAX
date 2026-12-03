import type { Team } from "./bindings/Team";

export const allySlots = ["ally1", "ally2", "ally3", "ally4", "ally5"] as const;
export const enemySlots = ["enemy1", "enemy2", "enemy3", "enemy4", "enemy5"] as const;
export type PlayerColorSlot = "self" | typeof allySlots[number] | typeof enemySlots[number];
export const reportPlayerDefaults = {
  ally1: "#39ad72", ally2: "#26988e", ally3: "#8dbd45", ally4: "#76d9a3", ally5: "#bacd77",
  enemy1: "#ed5456", enemy2: "#ef805a", enemy3: "#bb3f62", enemy4: "#f49b9c", enemy5: "#cd6c98",
};

/** Assign slots from the complete roster so that report sorting and filters cannot recolor players. */
export function reportPlayerSlots(roster: { id: number; team: Team | null }[], selfId: number | null,
  referenceTeam: Team | null): Map<number, PlayerColorSlot> {
  const ownTeam = roster.find(p => p.id === selfId)?.team;
  const friendly = ownTeam === "alpha" || ownTeam === "bravo" ? ownTeam : referenceTeam === "bravo" ? "bravo" : "alpha";
  const slots = new Map<number, PlayerColorSlot>();
  let ally = 0, enemy = 0;
  for (const p of [...roster].sort((a,b) => a.id - b.id)) {
    if (p.team !== "alpha" && p.team !== "bravo") continue;
    if (p.id === selfId) slots.set(p.id, "self");
    else if (p.team === friendly) slots.set(p.id, allySlots[ally++ % allySlots.length]);
    else slots.set(p.id, enemySlots[enemy++ % enemySlots.length]);
  }
  return slots;
}
