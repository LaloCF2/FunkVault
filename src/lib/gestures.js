// Gestos táctiles: jalar para actualizar y mantener presionado.
import { haptic } from "./haptics.js";

const THRESHOLD = 78;

/**
 * Jalar hacia abajo para actualizar (pull to refresh).
 * use:pullRefresh={{ onRefresh: async () => {...}, scroller: elemento (por defecto la página) }}
 */
export function pullRefresh(node, opts) {
  let options = opts || {};
  let startY = 0;
  let startX = 0;
  let pulling = false;
  let active = false;
  let dist = 0;
  let busy = false;
  let armed = false;

  const ind = document.createElement("div");
  ind.className = "fv-ptr";
  ind.innerHTML =
    '<div class="fv-ptr-ball"><svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-3-6.7L21 8"/><path d="M21 3v5h-5"/></svg><span class="fv-ptr-dots"><i></i><i></i><i></i></span></div>';
  document.body.appendChild(ind);

  const scrollTop = () => (options.scroller ? options.scroller.scrollTop : window.scrollY || document.documentElement.scrollTop);

  function render() {
    const p = Math.min(dist / THRESHOLD, 1);
    ind.style.setProperty("--y", `${Math.min(dist, THRESHOLD * 1.4)}px`);
    ind.style.setProperty("--p", p);
    ind.style.setProperty("--r", `${dist * 2.6}deg`);
    ind.classList.toggle("show", dist > 4 || busy);
    ind.classList.toggle("ready", p >= 1);
    node.style.transform = dist > 0 ? `translate3d(0, ${dist * 0.55}px, 0)` : "";
  }

  function start(e) {
    if (busy || e.touches.length !== 1 || scrollTop() > 2) return;
    // Que no se active dentro de algo que se desliza de lado, de una hoja o al arrastrar con las rayitas.
    if (e.target.closest?.(".no-ptr, .sheet, input, textarea, .grip-h, .dragging")) return;
    if (document.body.classList.contains("fv-dragging")) return;
    startY = e.touches[0].clientY;
    startX = e.touches[0].clientX;
    pulling = true;
    active = false;
    armed = false;
  }

  function move(e) {
    if (!pulling) return;
    if (document.body.classList.contains("fv-dragging")) {
      pulling = false;
      dist = 0;
      render();
      return;
    }
    const dy = e.touches[0].clientY - startY;
    const dx = e.touches[0].clientX - startX;
    if (!active) {
      if (Math.abs(dx) > Math.abs(dy) || dy < 8 || scrollTop() > 2) {
        if (Math.abs(dx) > 10 || dy < -4) pulling = false;
        return;
      }
      active = true;
      node.style.transition = "none";
      ind.style.transition = "none";
    }
    // Resistencia: cada vez cuesta más jalar.
    dist = Math.max(0, (dy - 8) * 0.5);
    if (dist >= THRESHOLD && !armed) {
      armed = true;
      haptic();
    } else if (dist < THRESHOLD && armed) {
      armed = false;
    }
    render();
  }

  async function end() {
    if (!pulling) return;
    pulling = false;
    if (!active) return;
    node.style.transition = "";
    ind.style.transition = "";
    if (dist >= THRESHOLD && options.onRefresh) {
      busy = true;
      ind.classList.add("busy");
      dist = THRESHOLD * 0.8;
      render();
      try {
        await Promise.all([options.onRefresh(), new Promise((r) => setTimeout(r, 600))]);
      } catch {
        /* el que actualiza ya avisa del error */
      }
      busy = false;
      ind.classList.remove("busy");
      haptic("confirm");
    }
    dist = 0;
    render();
  }

  node.addEventListener("touchstart", start, { passive: true });
  node.addEventListener("touchmove", move, { passive: true });
  node.addEventListener("touchend", end);
  node.addEventListener("touchcancel", end);

  return {
    update(o) {
      options = o || {};
    },
    destroy() {
      node.removeEventListener("touchstart", start);
      node.removeEventListener("touchmove", move);
      node.removeEventListener("touchend", end);
      node.removeEventListener("touchcancel", end);
      ind.remove();
    },
  };
}

/**
 * Mantener presionado (long press). use:longPress={() => ...}
 * Después de un toque largo, el clic que sigue se ignora.
 */
export function longPress(node, fn) {
  let handler = fn;
  let timer = null;
  let sx = 0;
  let sy = 0;
  let fired = false;

  function down(e) {
    if (e.button && e.button !== 0) return;
    fired = false;
    sx = e.clientX;
    sy = e.clientY;
    clearTimeout(timer);
    timer = setTimeout(() => {
      fired = true;
      haptic("heavy");
      handler?.(e);
    }, 430);
  }
  function move(e) {
    if (Math.abs(e.clientX - sx) > 9 || Math.abs(e.clientY - sy) > 9) clearTimeout(timer);
  }
  function cancel() {
    clearTimeout(timer);
  }
  function click(e) {
    if (fired) {
      e.stopPropagation();
      e.preventDefault();
      fired = false;
    }
  }
  function menu(e) {
    // Evita el menú del navegador al mantener presionado.
    e.preventDefault();
  }

  node.addEventListener("pointerdown", down);
  node.addEventListener("pointermove", move);
  node.addEventListener("pointerup", cancel);
  node.addEventListener("pointercancel", cancel);
  node.addEventListener("pointerleave", cancel);
  node.addEventListener("click", click, true);
  node.addEventListener("contextmenu", menu);
  return {
    update(f) {
      handler = f;
    },
    destroy() {
      clearTimeout(timer);
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", cancel);
      node.removeEventListener("pointercancel", cancel);
      node.removeEventListener("pointerleave", cancel);
      node.removeEventListener("click", click, true);
      node.removeEventListener("contextmenu", menu);
    },
  };
}
