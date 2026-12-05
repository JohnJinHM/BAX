import { invoke, isTauri } from "@tauri-apps/api/core";
import { getLocale, localeStorageKey, onLocaleChange, resolveLocale, setLocale, type Locale } from "./index";
import { refreshBindings } from "./dom";

function savedLanguage() {
  try { return localStorage.getItem(localeStorageKey); } catch { return null; }
}

export function chooseLanguage(language: Locale) {
  try { localStorage.setItem(localeStorageKey, language); } catch { /* The current window still switches. */ }
  const url = new URL(location.href);
  if (url.searchParams.has("lang")) {
    url.searchParams.set("lang", language);
    history.replaceState(history.state, "", url);
  }
  setLocale(language);
}

export function initLanguage() {
  const read = () => setLocale(resolveLocale(new URLSearchParams(location.search).get("lang"), savedLanguage(), navigator.languages));
  const reflect = () => {
    const language = getLocale();
    document.documentElement.lang = language;
    if (document.documentElement.classList.contains("overlay")) {
      document.title = language === "en" ? "BAX Overlay" : "BAX 悬浮窗";
    }
    refreshBindings(document);
    if (isTauri()) void invoke("set_native_language", { english: language === "en" })
      .catch(error => console.error("Native language update failed", error));
  };
  read();
  reflect();
  onLocaleChange(reflect);
  window.addEventListener("storage", event => {
    if (event.key === localeStorageKey || event.key === null) read();
  });
}
