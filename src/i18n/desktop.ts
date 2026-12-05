import { setLocale } from "./index";

/** 翻译精修期间，桌面窗口统一使用源语言。已有语言偏好留待恢复切换时使用。 */
export function initLanguage() {
  setLocale("zh-CN");
}
