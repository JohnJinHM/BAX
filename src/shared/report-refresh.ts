import type { ArchiveStatus } from "./bindings/ArchiveStatus";

/** A hidden window may receive several writes in one snapshot. */
export function reportChanged(archive: ArchiveStatus | undefined, previousSeq: number, matchId: number): boolean {
  if (!archive) return false;
  const writes = archive.reportSeq - previousSeq;
  if (writes <= 0) return false;
  return writes > archive.recentReports.length || archive.recentReports.slice(-writes).includes(matchId);
}
