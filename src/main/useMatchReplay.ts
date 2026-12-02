import { computed, onScopeDispose, ref, shallowRef, watch } from "vue";
import { commands, errorText } from "../shared/engine";
import type { MatchReplay } from "../shared/bindings/MatchReplay";
import type { ReplayPlayer } from "../shared/bindings/ReplayPlayer";

export function replayPlayerName(player: ReplayPlayer): string {
  return player.name || (player.id == null ? "归属未知" : `玩家 #${player.id}`);
}

export function useMatchReplay(selected: () => number | null) {
  const replay = shallowRef<MatchReplay | null>(null);
  const busy = ref("");
  const error = ref("");
  let revision = 0;

  async function read(action: "local" | "import" | "download") {
    const id = selected();
    if (id == null || busy.value) return;
    const request = ++revision;
    const previousError = error.value;
    busy.value = { local: "正在查找本机回放…", import: "正在选择并读取回放…", download: "正在下载回放…" }[action];
    error.value = "";
    try {
      const command = { local: commands.matchReplay, import: commands.importReplay, download: commands.downloadReplay }[action];
      const result = await command(id);
      if (request !== revision) return;
      if (result?.matchId === id) replay.value = result;
      else if (action === "import" && !result) error.value = previousError;
    } catch (e) {
      if (request === revision) error.value = errorText(e);
    } finally {
      if (request === revision) busy.value = "";
    }
  }

  watch(selected, () => {
    revision++;
    busy.value = "";
    error.value = "";
    replay.value = null;
    void read("local");
  }, { immediate: true, flush: "sync" });
  onScopeDispose(() => { revision++; });

  async function reveal() {
    if (!replay.value) return;
    const request = revision;
    try {
      await commands.revealFileLocation(replay.value.path);
    } catch (e) {
      if (request === revision) error.value = errorText(e);
    }
  }

  const byPlayer = computed(() => new Map(replay.value?.players.map(p => [p.id, p])));
  const targets = computed(() => {
    const units = new Map<number, { name: string; owner: string }>();
    for (const p of replay.value?.players ?? []) {
      for (const unit of p.units) {
        if (unit.netId != null) units.set(unit.netId, { name: unit.name, owner: replayPlayerName(p) });
      }
    }
    return units;
  });
  return { replay, busy, error, read, reveal, byPlayer, targets };
}
