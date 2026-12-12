import { tr } from "../i18n/vue";

const speakers = [
  "克格勃",
  "五角大楼",
  "莫菲特",
  "鲨鱼辣椒",
  "奥本海默",
  "爱因斯坦",
  "联合国",
  "白宫",
  "克里姆林宫",
  "国际原子能机构",
  "和平鸽",
  "末日时钟",
] as const;
const regular = [
  "{0}提醒你，热核概率为：",
  "{0}发来密电，核战概率为：",
  "{0}掐指一算，热核概率为：",
  "{0}紧急通知，核战风险为：",
  "{0}看了一眼手表，核战概率为：",
  "{0}沉默片刻后表示，热核概率为：",
  "{0}偷偷告诉你，核战概率为：",
  "{0}发来一份绝密报告，核战概率为：",
] as const;
const peaceful = [
  "{0}提醒你，暂无核战迹象。",
  "{0}表示，今天或许是和平的一天。",
] as const;
const certain = [
  "{0}提醒你，末日时钟已经敲响。",
  "{0}表示，和平只是暂时的。",
] as const;

export function drawLine() {
  const speaker = speakers[Math.floor(Math.random() * speakers.length)];
  const roll = Math.random();
  return (chance: number | null) => {
    if (chance == null) return tr("核挂载出动估算");
    const lines = chance === 0 ? peaceful : chance === 1 ? certain : regular;
    return tr(lines[Math.floor(roll * lines.length)], tr(speaker));
  };
}
