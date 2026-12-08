import type { ReplayLabelColors } from "./theme";

export function parseReplayLabelCode(input: unknown): ReplayLabelColors | null {
  if (typeof input !== "string") return null;
  const code = input.trim();
  // 11 个 RGB 色位各占 3 字节，Base64 编码正好 44 个字符。
  if (!/^[A-Za-z0-9+/]{44}$/.test(code)) return null;
  const bytes = atob(code);
  const colors = Array.from({ length: 11 }, (_, slot) => {
    const offset = slot * 3;
    const rgb = [...bytes.slice(offset, offset + 3)].map(byte => byte.charCodeAt(0).toString(16).padStart(2, "0"));
    return "#" + rgb.join("").toUpperCase();
  });
  return {
    self: colors[0],
    transferred: colors[1],
    allies: colors.slice(2, 6),
    enemies: colors.slice(6),
  };
}
