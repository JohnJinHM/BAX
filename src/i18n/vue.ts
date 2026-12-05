import { shallowRef } from "vue";
import { getLocale, label, onLocaleChange, t, type Message } from "./index";

// Vue tracks reads from templates, computed properties and chart option builders.
export const locale = shallowRef(getLocale());
onLocaleChange(() => { locale.value = getLocale(); });

export function tr(source: Message, ...args: (string | number | null | undefined)[]) {
  void locale.value;
  return t(source, ...args.map(value => value ?? ""));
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
