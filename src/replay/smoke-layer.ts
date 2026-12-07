import {
  Color, DynamicDrawUsage, InstancedBufferGeometry, InstancedInterleavedBuffer,
  InterleavedBufferAttribute, Mesh, PlaneGeometry, ShaderMaterial,
} from "three";
import { groundRingOverlay } from "./effects";
import { briefingTheme, type ReplayTheme, type SmokeSource } from "./theme";

export interface SmokeCue { x: number; z: number; r: number; start: number; duration: number; fade: number; source: SmokeSource }

function after(times: Float64Array, t: number) {
  let lo = 0, hi = times.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (times[mid] <= t) lo = mid + 1; else hi = mid;
  }
  return lo;
}

// One batch per scene for both event sources. Only active discs are submitted.
// Seeking changes the active window, not the number of GPU objects.
export function buildScreen(events: readonly SmokeCue[], height: (x: number, z: number) => number, colors = briefingTheme.smoke) {
  const cues = [...events].sort((a,b) => a.start - b.start);
  const starts = Float64Array.from(cues, c => c.start);
  const ends = Float64Array.from(cues, c => c.start + c.duration).sort();
  const stride = 8, packed = new Float32Array(stride * cues.length);
  let peak = 0, oldest = 0, longest = 0;
  for (let i = 0; i < cues.length; ++i) {
    const { x, z, r, start, duration, fade, source } = cues[i];
    while (oldest < ends.length && ends[oldest] <= start) ++oldest;
    longest = Math.max(longest, duration);
    peak = Math.max(peak, i - oldest + 1);
    packed.set([x, height(x,z) + .8, z, r, start, duration, fade, source === "shell" ? 26 : -16], i*stride);
  }

  const quad = new PlaneGeometry(2, 2);
  const geo = new InstancedBufferGeometry();
  geo.setIndex(quad.index);
  geo.setAttribute("position", quad.getAttribute("position"));
  const live = new InstancedInterleavedBuffer(new Float32Array(stride * Math.max(peak, 1)), stride);
  live.setUsage(DynamicDrawUsage);
  geo.setAttribute("disc", new InterleavedBufferAttribute(live, 4, 0));
  geo.setAttribute("cue", new InterleavedBufferAttribute(live, 4, 4));
  geo.instanceCount = 0;
  const material = new ShaderMaterial({
    ...groundRingOverlay,
    uniforms: { seconds: { value: 0 }, shellTint: { value: new Color() }, vehicleTint: { value: new Color() } },
    vertexShader: `
      attribute vec4 disc; // x, ground y, z, radius
      attribute vec4 cue; // start, lifetime, fade-out, signed dash count (vehicle < 0)
      uniform float seconds;
      uniform vec3 shellTint, vehicleTint;
      varying vec3 tint;
      varying vec2 local;
      varying float opacity;
      varying float segments;
      void main() {
        float age = seconds - cue.x;
        float k = 1. - clamp(age / .85, 0., 1.);
        float grow = 1. - .76 * k*k*k;
        // Integer count at final radius: no popping or rotating as the circle grows.
        segments = abs(cue.w);
        tint = cue.w > 0. ? shellTint : vehicleTint;
        // Five-second breath, ±10% relative opacity. World-position phase keeps
        // simultaneous screens out of lockstep; pause/seek/export use replay time.
        float breath = 1. + .10 * sin(age * (6.2831853 / 5.) + dot(disc.xz, vec2(.071, .037)));
        opacity = breath * smoothstep(0., .15, age) * (1. - smoothstep(cue.y - cue.z, cue.y, age));
        // XY quad faces upward in world XZ. Leave a little room for edge AA.
        local = position.xy * 1.06;
        vec2 offset = vec2(local.x, -local.y) * disc.w * grow;
        vec3 p = disc.xyz + vec3(offset.x, 0., offset.y);
        gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.);
      }`,
    fragmentShader: `
      varying vec3 tint;
      varying vec2 local;
      varying float opacity;
      varying float segments;
      void main() {
        float d = dot(local, local) - 1.;
        float aa = max(fwidth(d), .001);
        float fill = 1. - smoothstep(-aa, aa, d);
        float edge = 1. - smoothstep(aa * .40, aa * 1.75, abs(d));
        // Evaluate angular phase only at the rim. Differentiate local UVs before the
        // branch, not the wrapped angle, so the atan seam has the same AA as any dash.
        vec2 dx = dFdx(local), dy = dFdy(local);
        if (edge > 0.) {
          float cycles = segments / 6.2831853;
          float phase = atan(local.y, local.x) * cycles;
          vec2 tangent = vec2(-local.y, local.x);
          float footprint = cycles * (abs(dot(tangent, dx)) + abs(dot(tangent, dy)));
          float blur = clamp(.5 * footprint, .001, .16);
          float dash = 1. - smoothstep(.32 - blur, .32 + blur, abs(fract(phase + .5) - .5));
          edge *= mix(dash, .64, smoothstep(.35, .95, footprint));
        }
        // Flat, neutral coverage, not additive blast light. No noise or textures.
        float alpha = (.165 * fill + .55 * edge) * opacity;
        if (alpha <= .001) discard;
        gl_FragColor = vec4(tint, alpha);
      }`,
  });
  const mesh = new Mesh(geo, material);
  mesh.name = "ReplaySmokeScreens";
  mesh.visible = false;
  mesh.frustumCulled = false; // vertex shader places the instances, not the base geometry
  mesh.renderOrder = 4; // above map layers, below impact and selection rings (5+)
  let begun = -1, expired = -1;
  function sample(time: number, show = true) {
    if (!show) { mesh.visible = false; return; }
    material.uniforms.seconds.value = time;
    const right = after(starts, time), gone = after(ends, time);
    mesh.visible = right > gone;
    if (right === begun && gone === expired) return;
    begun = right; expired = gone;
    geo.instanceCount = 0;
    if (!mesh.visible) return;
    for (let i = after(starts, time - longest); i < right; ++i) {
      if (time >= cues[i].start + cues[i].duration) continue;
      const dst = geo.instanceCount++ * stride;
      for (let j = 0; j < stride; ++j) live.array[dst + j] = packed[i * stride + j];
    }
    live.clearUpdateRanges();
    live.addUpdateRange(0, geo.instanceCount * stride);
    live.needsUpdate = true;
  }
  function setColors(colors: ReplayTheme["smoke"]) {
    // This overlay writes display-space RGB directly, like the original neutral tint.
    material.uniforms.shellTint.value.set(colors.shell).convertLinearToSRGB();
    material.uniforms.vehicleTint.value.set(colors.vehicle).convertLinearToSRGB();
  }
  setColors(colors);
  return { mesh, sample, setColors, dispose() { mesh.removeFromParent(); geo.dispose(); material.dispose(); } };
}
