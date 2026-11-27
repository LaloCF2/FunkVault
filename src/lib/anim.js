// Transiciones de las pantallas que se abren encima (entran y salen por la derecha completas).
import { fly } from "svelte/transition";
import { cubicOut, cubicIn } from "svelte/easing";
import { motion } from "./store.svelte.js";

const width = () => (typeof window !== "undefined" ? window.innerWidth : 420);

export function panelIn(node) {
  return fly(node, { x: width(), duration: motion(340), easing: cubicOut, opacity: 1 });
}

export function panelOut(node) {
  return fly(node, { x: width(), duration: motion(260), easing: cubicIn, opacity: 1 });
}

/** Para pantallas que suben desde abajo (instalar). */
export function riseIn(node) {
  return fly(node, { y: 80, duration: motion(380), easing: cubicOut });
}

export function riseOut(node) {
  return fly(node, { y: 80, duration: motion(240), easing: cubicIn });
}
