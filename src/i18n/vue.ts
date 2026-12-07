import { shallowRef } from "vue";
import { getLocale, label, onLocaleChange, t, type Message } from "./index";

// Vue tracks reads from templates, computed properties and chart option builders.
export const locale = shallowRef(getLocale());
onLocaleChange(() => { locale.value = getLocale(); });

export function tr(source: Message, ...args: (string | number | null | undefined)[]) {
  void locale.value;
  return t(source, ...args.map(value => value ?? ""));
}

// Short captions for graphs and the live HUD. Keep full labels in descriptions and tooltips.
const compactEnglish = {
  "击毁": "Kills", "占领": "Captures", "侦察": "Recon", "固定翼": "Fixed-wing",
  "胜率": "Odds", "占点": "Zones",
} as const satisfies Partial<Record<Message, string>>;

export function compactLabel(source: keyof typeof compactEnglish) {
  return locale.value === "en" ? compactEnglish[source] : source;
}

/** Only use for application-owned labels supplied by the engine. */
export function displayLabel(source: string) {
  void locale.value;
  return label(source);
}

export function specializationName(name: string) {
  return name.split(" + ").map(part => {
    const unknown = /^专精 #(\d+)$/.exec(part);
    return unknown ? tr("专精 #{0}", unknown[1]) : displayLabel(part);
  }).join(" + ");
}
