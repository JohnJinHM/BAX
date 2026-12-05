// 回放渲染器：不依赖 Vue 与 Tauri。BAX 的比赛记录页和独立查看器 BA-Replay 都用 viewer.ts 的 ReplayViewer；
// BAX 的预览页 dev/replay.html 直接调用各图层。代码在 BAX 里维护，BA-Replay 用同步脚本整目录复制。

export { coverMap, loadCoverMap, TerrainClass, type CoverMap, type RawCoverGrid } from "./cover";
export { EffectLayer, FLASH_SECONDS, IMPACT_SECONDS, PULSE_SECONDS } from "./effects";
export {
  modelScale, modelSpecs, projectileKinds, projectileModelKinds, unitModel, unitModelKinds,
  type ModelKind, type ModelSpec, type ProjectileKind, type UnitModel,
} from "./models";
export {
  extractBareEarthGrid, extractBuildingGroundRecords, findMap, loadMapIndex, loadReplayMap, matchZones,
  type BuildingGroundRecord, type MapEntry, type MapInfo, type MapObjective, type ReplayMap,
} from "./maps";
export { ObjectiveLayer, type ZoneOwner, type ZoneShape } from "./objectives";
export { clock, MatchPlayback, type MatchLayers, type MatchOptions } from "./playback";
export { ProjectileLayer, projectileStyle } from "./projectiles";
export {
  flightAt, heading, lastBreak, lowerBound, prepareScene, sampleTrack, shotFlight, unitPhase, WRECK_SECONDS,
  type Flight, type Point3, type ReplayScene, type SceneAmmo, type SceneFile, type SceneMissile, type SceneShot, type SceneUnit, type UnitPhase,
} from "./scene";
export { perspectiveClipPlanes, ReplayStage } from "./stage";
export { glbTerrain, heightfieldTerrain, type Bounds, type BuildingBox, type BuildingFootprint, type BuildingTemplate, type ReplayTerrain } from "./terrain";
export { assignPlayerStyles, briefingTheme, playerLabels, replayThemes, thermalTheme, type PlayerStyle, type ReplayTheme } from "./theme";
export { smoothTrack } from "./tracks";
export { appendTrail, TrailLayer } from "./trails";
export { isAirborneType, maxSpeedOf, modelKindOf, UnitType, type UnitVariant } from "./unit-kinds";
export { UnitLayer, type UnitDraw } from "./unit-layer";
export { ReplayViewer, type UnitCard, type ViewerLayers, type ViewerOptions, type ViewerPalette, type ViewName } from "./viewer";
