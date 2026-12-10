export type AirCountry = "us" | "ru";
export type AirSide = "ally" | "enemy";
export interface AirLineup {
  allyCountry: AirCountry | null;
  enemyCountry: AirCountry | null;
  sides: Record<number, AirSide>;
}
export const autoLineup = (): AirLineup => ({ allyCountry: null, enemyCountry: null, sides: {} });
export function copyLineup(source?: AirLineup): AirLineup {
  return source ? { ...source, sides: { ...source.sides } } : autoLineup();
}
