import maps from "../../crates/bax-store/src/reports/maps-en.json";
import appEnglish from "./en.json";
import replayEnglish from "./replay-en.json";
import singular from "./en-one.json";

const english = { ...replayEnglish, ...appEnglish };
const singularForms: Partial<Record<keyof typeof english, string>> = singular;
const plurals = new Intl.PluralRules("en");

export type Locale = "zh-CN" | "en";
export type Message = keyof typeof english;
export type Argument = string | number;
export const localeStorageKey = "bax.locale";

function supported(value: string | null): Locale | undefined {
  switch (value?.toLowerCase().split("-")[0]) {
    case "zh": return "zh-CN";
    case "en": return "en";
  }
}

export function resolveLocale(url: string | null, saved: string | null, languages: readonly string[]): Locale {
  return supported(url) ?? supported(saved) ?? languages.map(supported).find(Boolean) ?? "en";
}

let current: Locale = "zh-CN";
const listeners = new Set<() => void>();

export const getLocale = () => current;
export function setLocale(locale: Locale) {
  if (current === locale) return;
  current = locale;
  listeners.forEach(refresh => refresh());
}

export function onLocaleChange(refresh: () => void) {
  listeners.add(refresh);
  return () => { listeners.delete(refresh); };
}

export function isMessage(source: string): source is Message {
  return Object.hasOwn(english, source);
}

// Source-language keys keep the shared renderer's original wording as the fallback.
export function t(source: Message, ...args: Argument[]): string {
  let message: string = source;
  if (current === "en") {
    const one = singularForms[source];
    message = one && (args[0] === "1" || (typeof args[0] === "number" && plurals.select(args[0]) === "one")) ? one : english[source];
  }
  return args.length ? message.replace(/\{(\d+)\}/g, (_, index: string) => String(args[Number(index)])) : message;
}

/** Serializable across the import worker boundary. Format when the UI reads the error. */
export class MessageError extends Error {
  constructor(readonly source: Message, readonly args: Argument[] = []) { super(); }
  get message() { return t(this.source, ...this.args); }
}

/** For authored metadata such as model parts or theme names. */
export const label = (source: string) => isMessage(source) ? t(source) : source;

/** Only translate known map names, never custom scenario titles. */
export function mapName(source: string) {
  return current === "en" && Object.hasOwn(maps, source) ? maps[source as keyof typeof maps] : source;
}
