import { tr } from "../i18n/vue";
import { computed, onScopeDispose, ref, shallowRef, watch } from "vue";
import { archivedReplay, commands, errorText } from "../shared/engine";
import type { MatchDestructions } from "../shared/bindings/MatchDestructions";
import type { MatchReplay } from "../shared/bindings/MatchReplay";
import type { ReplayPlayer } from "../shared/bindings/ReplayPlayer";

export function replayPlayerName(player: ReplayPlayer): string {
  return player.name || (player.id == null ? tr("归属未知") : tr("玩家 #{0}", player.id));
}

export function useMatchReplay(selected: () => number | null) {
  const replay = shallowRef<MatchReplay | null>(null);
  const available = ref<boolean | null>(null);
  const busy = ref("");
  const error = ref("");
  let revision = 0;
  const remote = shallowRef<MatchDestructions | null>(null);
  const listLoading = ref(false);
  const listError = ref("");
  const destructions = computed(() => remote.value ?? replay.value);
  let listRevision = 0;

  async function loadDestructions() {
    const id = selected();
    if (id == null || listLoading.value) return;
    const request = ++listRevision;
    listLoading.value = true;
    listError.value = "";
    try {
      const result = await commands.matchDestructions(id);
      if (request === listRevision && (result == null || result.matchId === id)) remote.value = result;
    } catch (err) {
      if (request === listRevision) listError.value = errorText(err);
    } finally {
      if (request === listRevision) {
        listLoading.value = false;
        // Offline scoreboards can use the local destruction list without opening the 3D viewer.
        if (!remote.value && !replay.value) void readLocal();
      }
    }
  }

  async function readLocal() {
    const id = selected();
    if (id == null || busy.value) return;
    const request = ++revision;
    busy.value = tr("正在查找本机回放…");
    error.value = "";
    try {
      const result = await commands.matchReplay(id);
      if (request !== revision) return;
      if (result?.matchId === id) {
        replay.value = result;
        available.value = true;
      }
    } catch (e) {
      if (request === revision) error.value = errorText(e);
    } finally {
      if (request === revision) busy.value = "";
    }
  }

  watch(selected, async (id, _, onCleanup) => {
    revision++;
    listRevision++;
    remote.value = null;
    listLoading.value = false;
    listError.value = "";
    busy.value = "";
    error.value = "";
    replay.value = null;
    available.value = null;
    if (id == null) return;
    let current = true;
    onCleanup(() => { current = false; });
    try {
      const found = await commands.hasMatchReplay(id);
      if (current && available.value === null) available.value = found;
    } catch (e) {
      if (current && available.value === null) {
        available.value = false;
        error.value = errorText(e);
      }
    }
  }, { immediate: true, flush: "sync" });
  watch(archivedReplay, file => {
    if (file && file.matchId === selected()) available.value = true;
  }, { flush: "sync" });
  onScopeDispose(() => { revision++; listRevision++; });

  async function reveal() {
    const id = selected();
    if (id == null || busy.value) return;
    const request = ++revision;
    busy.value = tr("正在定位本机回放…");
    error.value = "";
    try {
      const local = await commands.matchReplay(id);
      if (request !== revision) return;
      if (local?.matchId !== id) {
        replay.value = null;
        available.value = false;
        error.value = tr("本机未找到本场回放。");
        return;
      }
      replay.value = local;
      available.value = true;
      await commands.revealFileLocation(local.path);
    } catch (e) {
      if (request === revision) error.value = errorText(e);
    } finally {
      if (request === revision) busy.value = "";
    }
  }

  async function download() {
    const id = selected();
    if (id == null || busy.value || available.value !== false) return;
    const request = ++revision;
    busy.value = tr("正在下载回放…");
    error.value = "";
    try {
      await commands.downloadReplayFile(id);
    } catch (e) {
      if (request === revision) error.value = errorText(e);
    } finally {
      if (request === revision) busy.value = "";
    }
  }

  const byPlayer = computed(() => new Map(destructions.value?.players.map(p => [p.id, p])));
  const targets = computed(() => {
    const units = new Map<number, { name: string; owner: string }>();
    for (const p of destructions.value?.players ?? []) {
      for (const unit of p.units) {
        if (unit.netId != null) units.set(unit.netId, { name: unit.name, owner: replayPlayerName(p) });
      }
    }
    return units;
  });
  return { replay, available, destructions, listError, listLoading, loadDestructions, busy, error, reveal, download, byPlayer, targets };
}
