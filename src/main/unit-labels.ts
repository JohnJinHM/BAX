import { displayLabel, locale, tr } from "../i18n/vue";
import englishLoadouts from "../i18n/loadouts-en.json";

// The engine stores source-language captions in archives. Keep identifiers and
// raw archives stable; resolve the language when the report is displayed.
const loadouts: Readonly<Record<string, string>> = englishLoadouts;
export function loadoutCaption(source: string, omitSlot = false) {
  const caption = locale.value === "en" && Object.hasOwn(loadouts, source) ? loadouts[source] : source;
  return omitSlot ? caption.replace(/^.*? · /, "") : caption;
}

export function unitName(source: string) {
  const id = /^单位 #(\d+)$/.exec(source);
  return id ? tr("单位 #{0}", id[1]) : displayLabel(source);
}
