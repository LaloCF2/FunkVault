// Vibración cortita (se apaga en Ajustes > Vibración al tocar).
import { api, isTauri } from "./api.js";
import { app } from "./store.svelte.js";

let last = 0;
/** kind: "tap" (ligera) | "confirm" | "heavy" */
export function haptic(kind = "tap") {
  if (!app.settings.haptics || !isTauri) return;
  const now = Date.now();
  if (now - last < 40) return;
  last = now;
  api.native("haptic", { id: kind }).catch(() => {});
}
