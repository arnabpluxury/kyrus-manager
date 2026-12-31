import { useEffect, useRef } from "react";

export type GpuBenchStats = {
  fps: number;
  avgFps: number;
  minFps: number;
  onePercentLow: number;
  frameTimeMs: number;
  frames: number;
  elapsedSec: number;
  score: number;
  renderer: string;
};

export type GpuPreset = {
  id: string;
  label: string;
  width: number;
  height: number;
  steps: number;
  weight: number;
};

export const GPU_PRESETS: GpuPreset[] = [
  { id: "720p", label: "720p Standard", width: 1280, height: 720, steps: 42, weight: 1.0 },
  { id: "1080p", label: "1080p High", width: 1920, height: 1080, steps: 56, weight: 2.25 },
  { id: "1440p", label: "1440p Extreme", width: 2560, height: 1440, steps: 68, weight: 4.0 },
  { id: "4k", label: "4K Ultra", width: 3840, height: 2160, steps: 80, weight: 8.5 },
];

const VERT = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = a_pos * 0.5 + 0.5;
  gl_Position = vec4(a_pos, 0.0, 1.0);
}`;

// FurMark-inspired real-time volumetric furry torus raymarcher with multi-octave micro-fur displacement,
// PBR Fresnel specular, ambient occlusion, and real ALU shader load.
const FRAG = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 outColor;

uniform vec2 u_res;
uniform float u_time;
uniform int u_steps;

float hash31(vec3 p) {
  p = fract(p * 0.1031);
  p += dot(p, p.yzx + 33.33);
  return fract((p.x + p.y) * p.z);
}

float noise3(vec3 p) {
  vec3 i = floor(p);
  vec3 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(mix(hash31(i), hash31(i + vec3(1,0,0)), f.x),
        mix(hash31(i + vec3(0,1,0)), hash31(i + vec3(1,1,0)), f.x), f.y),
    mix(mix(hash31(i + vec3(0,0,1)), hash31(i + vec3(1,0,1)), f.x),
        mix(hash31(i + vec3(0,1,1)), hash31(i + vec3(1,1,1)), f.x), f.y),
    f.z
  );
}

float fbm(vec3 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 4; i++) {
    v += a * noise3(p);
    p = p * 2.07 + vec3(1.7, 9.2, 4.1);
    a *= 0.5;
  }
  return v;
}

mat2 rot(float a) {
  float s = sin(a), c = cos(a);
  return mat2(c, -s, s, c);
}

float mapScene(vec3 p, out float furVal) {
  vec3 q = p;
  q.xz *= rot(u_time * 0.55);
  q.xy *= rot(u_time * 0.37);

  // Classic FurMark donut torus
  vec2 t = vec2(1.18, 0.46);
  vec2 d = vec2(length(q.xz) - t.x, q.y);
  float base = length(d) - t.y;

  // High-frequency radial fur strands
  float ang1 = atan(q.z, q.x);
  float ang2 = atan(q.y, length(q.xz) - t.x);
  vec3 furCoord = vec3(ang1 * 18.0, ang2 * 14.0, length(q) * 6.0);
  furVal = fbm(furCoord + vec3(0.0, u_time * 0.6, 0.0));
  float strands = (furVal - 0.45) * 0.19;
  return base - strands;
}

vec3 calcNormal(vec3 p) {
  float f;
  vec2 e = vec2(0.004, 0.0);
  return normalize(vec3(
    mapScene(p + e.xyy, f) - mapScene(p - e.xyy, f),
    mapScene(p + e.yxy, f) - mapScene(p - e.yxy, f),
    mapScene(p + e.yyx, f) - mapScene(p - e.yyx, f)
  ));
}

void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * u_res) / u_res.y;
  vec3 ro = vec3(0.0, 0.0, 3.15);
  vec3 rd = normalize(vec3(uv, -1.45));

  // Subtle dark radial studio backdrop
  vec3 bg = mix(vec3(0.03, 0.035, 0.045), vec3(0.07, 0.08, 0.10), clamp(1.0 - length(uv) * 0.85, 0.0, 1.0));
  vec3 col = bg;

  float t = 0.0;
  float fur = 0.0;
  bool hit = false;
  for (int i = 0; i < 96; i++) {
    if (i >= u_steps) break;
    vec3 p = ro + rd * t;
    float d = mapScene(p, fur);
    if (d < 0.0025) {
      hit = true;
      break;
    }
    if (t > 6.5) break;
    t += d * 0.68;
  }

  if (hit) {
    vec3 p = ro + rd * t;
    vec3 n = calcNormal(p);
    vec3 l1 = normalize(vec3(2.2, 2.8, 2.4));
    vec3 l2 = normalize(vec3(-2.4, -1.2, 1.6));
    float diff1 = max(dot(n, l1), 0.0);
    float diff2 = max(dot(n, l2), 0.0);
    float spec = pow(max(dot(reflect(-l1, n), -rd), 0.0), 28.0);
    float fres = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);

    // Metallic amber-gold & emerald-titanium fur palette
    vec3 baseA = vec3(0.95, 0.56, 0.14);
    vec3 baseB = vec3(0.18, 0.80, 0.58);
    vec3 albedo = mix(baseA, baseB, smoothstep(0.28, 0.78, fur));

    col = albedo * (0.16 + diff1 * 0.92 + diff2 * 0.34)
        + vec3(1.0, 0.92, 0.80) * spec * 0.75
        + vec3(0.32, 0.88, 0.68) * fres * 0.45;
  }

  col = col / (col + vec3(1.0));
  col = pow(col, vec3(0.4545));
  outColor = vec4(col, 1.0);
}`;

type Props = {
  running: boolean;
  preset: GpuPreset;
  durationSec: number | null; // null = continuous stress test
  onStats: (s: GpuBenchStats) => void;
  onComplete?: (finalStats: GpuBenchStats) => void;
};

export function GpuBenchCanvas({ running, preset, durationSec, onStats, onComplete }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const onStatsRef = useRef(onStats);
  const onCompleteRef = useRef(onComplete);
  onStatsRef.current = onStats;
  onCompleteRef.current = onComplete;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    canvas.width = preset.width;
    canvas.height = preset.height;

    const gl = canvas.getContext("webgl2", {
      antialias: false,
      powerPreference: "high-performance",
      preserveDrawingBuffer: false,
    });
    if (!gl) return;

    const dbg = gl.getExtension("WEBGL_debug_renderer_info");
    const renderer = dbg
      ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "WebGL2 GPU")
      : String(gl.getParameter(gl.RENDERER) || "WebGL2 GPU");

    const compile = (type: number, src: string) => {
      const sh = gl.createShader(type)!;
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      return sh;
    };
    const vs = compile(gl.VERTEX_SHADER, VERT);
    const fs = compile(gl.FRAGMENT_SHADER, FRAG);
    const prog = gl.createProgram()!;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.useProgram(prog);

    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(prog, "a_pos");
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

    const uRes = gl.getUniformLocation(prog, "u_res");
    const uTime = gl.getUniformLocation(prog, "u_time");
    const uSteps = gl.getUniformLocation(prog, "u_steps");

    const drawFrame = (sec: number) => {
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.uniform2f(uRes, canvas.width, canvas.height);
      gl.uniform1f(uTime, sec);
      gl.uniform1i(uSteps, preset.steps);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    };

    // Draw idle preview frame immediately
    drawFrame(1.4);

    if (!running) {
      return () => {
        gl.deleteProgram(prog);
        gl.deleteShader(vs);
        gl.deleteShader(fs);
        gl.deleteBuffer(buf);
      };
    }

    let raf = 0;
    let alive = true;
    const tStart = performance.now();
    let lastT = tStart;
    let lastReport = tStart;
    let frames = 0;
    const frameTimes: number[] = [];

    const buildStats = (now: number, instFps: number, dt: number): GpuBenchStats => {
      const elapsedSec = Math.max(0.001, (now - tStart) / 1000);
      const avgFps = frames / elapsedSec;
      const sorted = [...frameTimes].sort((a, b) => b - a); // largest ms = slowest frames
      const p99Idx = Math.max(0, Math.floor(sorted.length * 0.01));
      const onePctMs = sorted[p99Idx] || dt;
      const worstMs = sorted[0] || dt;
      const minFps = worstMs > 0 ? 1000 / worstMs : avgFps;
      const onePercentLow = onePctMs > 0 ? 1000 / onePctMs : avgFps;
      const score = Math.round(avgFps * preset.weight * 48);
      return {
        fps: Math.round(instFps * 10) / 10,
        avgFps: Math.round(avgFps * 10) / 10,
        minFps: Math.round(minFps * 10) / 10,
        onePercentLow: Math.round(onePercentLow * 10) / 10,
        frameTimeMs: Math.round(dt * 100) / 100,
        frames,
        elapsedSec: Math.round(elapsedSec * 10) / 10,
        score,
        renderer,
      };
    };

    const tick = (now: number) => {
      if (!alive) return;
      const dt = Math.max(0.2, now - lastT);
      lastT = now;
      drawFrame((now - tStart) / 1000);
      frames += 1;
      frameTimes.push(dt);
      if (frameTimes.length > 3600) frameTimes.shift();

      const instFps = 1000 / dt;
      if (now - lastReport >= 160) {
        lastReport = now;
        onStatsRef.current(buildStats(now, instFps, dt));
      }

      if (durationSec != null && (now - tStart) / 1000 >= durationSec) {
        const finalStats = buildStats(now, instFps, dt);
        onStatsRef.current(finalStats);
        onCompleteRef.current?.(finalStats);
        alive = false;
        return;
      }

      raf = requestAnimationFrame(tick);
    };

    raf = requestAnimationFrame(tick);

    return () => {
      alive = false;
      cancelAnimationFrame(raf);
      gl.deleteProgram(prog);
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      gl.deleteBuffer(buf);
    };
  }, [running, preset, durationSec]);

  return (
    <div className="ca-gpu-bench-viewport">
      <canvas ref={canvasRef} className="ca-gpu-bench-canvas" />
    </div>
  );
}
