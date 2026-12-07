import { heading, sampleTrack, type Flight, type ReplayScene } from "./scene";
import type { SmokeCue } from "./smoke-layer";
import { UnitType } from "./unit-kinds";

// BA-Units Ammunitions (1.3.0): GenerateSmoke, SmokeRadius, SmokeDuration.
// These IDs are the indirect-fire rounds, including the smaller rocket screen.
const shellRadius = new Map([
  ...[68, 87, 132, 136, 149, 152, 192, 193, 237, 349, 414, 420, 606, 612].map(id => [id, 50] as const),
  [73, 30] as const,
]);
export const isSmokeShell = (id: number) => shellRadius.has(id);
export type SmokeActivation = SmokeCue & { unit: number };

/** Built once on map load. Share the projectile renderer's exact flight for ground impacts. */
export function smokeEvents(scene: ReplayScene, flight: (shotIndex: number) => Flight | null): SmokeActivation[] {
  const cues: SmokeActivation[] = [];
  scene.shots.forEach((shot, index) => {
    const r = shellRadius.get(shot.ammo);
    if (r === undefined) return;
    const f = flight(index);
    if (f) cues.push({ source: "shell", unit: shot.shooter, x: f.to.x, z: f.to.z, r, start: shot.t + f.duration, duration: 60, fade: 3 });
  });
  const p = { x: 0, y: 0, z: 0 };
  for (const [start, id] of scene.vehicleSmoke) {
    const u = scene.byId.get(id);
    if (!u || u.type !== UnitType.Vehicle || !sampleTrack(u.track, start, p)) continue;
    // The activation has no emitter transform. Use the model's displayed heading
    // when there is a measured direction of travel; otherwise centre it on the hull.
    const yaw = heading(u.track, start, NaN), offset = 7;
    const x = p.x + (Number.isFinite(yaw) ? Math.sin(yaw) * offset : 0);
    const z = p.z + (Number.isFinite(yaw) ? Math.cos(yaw) * offset : 0);
    // Vehicle ability ammo 268. The brief exit transition is for replay readability.
    cues.push({ source: "vehicle", unit: id, x, z, r: 35, start, duration: 30, fade: 2.3 });
  }
  return cues;
}
