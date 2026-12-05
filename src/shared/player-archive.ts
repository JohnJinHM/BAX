import type { ArchiveStatus } from "./bindings/ArchiveStatus";

export function playerArchiveRevision(archive: ArchiveStatus | undefined, id: number) {
  return archive?.playerRevisions?.[id] ?? archive?.resetSeq ?? 0;
}
