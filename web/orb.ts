// Roventis orb — TypeScript source for HTML/CSS preview surfaces.
// The native app renders the orb in Slint (src/main.rs NeuralOrb);
// this mirrors state colours/speeds for web previews. No Electron.
export type OrbState = "idle"|"wake"|"listening"|"thinking-easy"|"thinking-normal"
  |"thinking-hard"|"tool"|"speaking"|"done"|"error";
export const ORB: Record<OrbState, { core: string; speed: number; radius: number }> = {
  idle:              { core: "#E5484D", speed: 0.6, radius: 0.62 },
  wake:              { core: "#F2555A", speed: 3.0, radius: 0.86 },
  listening:         { core: "#3FB68B", speed: 1.8, radius: 0.78 },
  "thinking-easy":   { core: "#A79DF5", speed: 1.6, radius: 0.66 },
  "thinking-normal": { core: "#7C6CF0", speed: 3.2, radius: 0.74 },
  "thinking-hard":   { core: "#7C6CF0", speed: 6.0, radius: 0.88 },
  tool:              { core: "#E8A33D", speed: 4.5, radius: 0.80 },
  speaking:          { core: "#F08A8E", speed: 2.4, radius: 0.76 },
  done:              { core: "#3FB68B", speed: 1.0, radius: 0.70 },
  error:             { core: "#8E2B33", speed: 0.4, radius: 0.54 },
};
export function orbStyle(state: OrbState, reducedMotion: boolean): string {
  const o = ORB[state];
  const anim = reducedMotion ? "none" : `orb-pulse ${6 / o.speed}s ease-in-out infinite`;
  return `background:${o.core};border-radius:50%;animation:${anim}`;
}
