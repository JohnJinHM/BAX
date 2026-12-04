import { Group, Mesh, PlaneGeometry, ShaderMaterial, Vector3, type Scene } from "three";
import { lowerBound, type SceneSupply } from "./scene";

// 本地游戏 GameConfig 引用的 SupplyConfig.ResupplyRadius（Unity 世界单位）。
const radius = 75;

function discMaterial(active: boolean) {
  return new ShaderMaterial({
    uniforms: { uActive: { value: Number(active) }, uTime: { value: 0 } },
    vertexShader: `
      varying vec2 point;
      void main() {
        point = 2.0 * uv - 1.0;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }`,
    fragmentShader: `
      uniform float uActive, uTime;
      varying vec2 point;
      void main() {
        float r = length(point);
        float aa = clamp(fwidth(r), 0.003, 0.09);
        float band = max(0.036, aa * 1.3);
        float outer = 1.0 - smoothstep(1.0 - aa, 1.0, r);
        float rim = smoothstep(1.0 - band - aa, 1.0 - band, r) * outer;
        float halo = smoothstep(1.0 - band - 0.045, 1.0 - band, r) * outer;
        float phase = atan(point.y, point.x) - uTime * 3.14159;
        float sweep = pow(0.5 + 0.5 * cos(phase), 7.0) * uActive;
        float opacity = 0.85 * (rim * (0.56 + 0.12 * uActive) + halo * sweep * 0.32);
        if (opacity < 0.001) discard;
        vec3 color = mix(vec3(0.57, 0.60, 0.63), vec3(1.0, 0.59, 0.035), uActive);
        gl_FragColor = vec4(mix(color, vec3(1.0, 0.92, 0.48), sweep), opacity);
        #include <colorspace_fragment>
      }`,
    transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2,
  });
}

export class SupplyLayer {
  private root = new Group();
  private idle = discMaterial(false);
  private consuming = discMaterial(true);
  private entries: { data: SceneSupply; disc: Mesh<PlaneGeometry, ShaderMaterial>; anchor: Vector3 }[] = [];

  constructor(scene: Scene) {
    scene.add(this.root);
  }

  build(supplies: SceneSupply[], height: (x: number, z: number) => number) {
    this.clear();
    for (const data of supplies) {
      const geometry = new PlaneGeometry(radius * 2, radius * 2, 10, 10).rotateX(-Math.PI / 2);
      const pos = geometry.getAttribute("position");
      for (let i = 0; i < pos.count; i++) pos.setY(i, height(data.x + pos.getX(i), data.z + pos.getZ(i)) + 1.6);
      const disc = new Mesh(geometry, this.idle);
      disc.position.set(data.x, 0, data.z);
      disc.visible = false;
      this.root.add(disc);
      this.entries.push({ data, disc, anchor: new Vector3(data.x, height(data.x, data.z) + 3, data.z) });
    }
  }

  draw(time: number) {
    this.consuming.uniforms.uTime.value = time;
    for (const { data, disc } of this.entries) {
      disc.visible = time >= data.born && time < (data.end ?? Infinity);
      if (!disc.visible) continue;
      const span = data.active[lowerBound(data.active, time, interval => interval[1])];
      disc.material = span && span[0] <= time && time < span[1] ? this.consuming : this.idle;
    }
  }

  *visibleLabels() {
    for (const entry of this.entries) if (entry.disc.visible) yield entry;
  }

  clear() {
    for (const { disc } of this.entries) disc.geometry.dispose();
    this.entries = [];
    this.root.clear();
  }

  dispose() {
    this.clear();
    this.root.removeFromParent();
    this.idle.dispose();
    this.consuming.dispose();
  }
}
