// Botón atrás de Android.
// Cada cosa que se abre encima (panel, hoja inferior, diálogo) se registra aquí;
// al presionar atrás se cierra solo la última que se abrió.
// Android llama a window.__fvBack() (ver FunkVaultPlugin.kt): si devuelve false, la app se va al fondo.

const stack = [];
let fallback = () => false;

// Con algo abierto encima, el fondo animado se pausa (menos trabajo para el celular).
function markLayers() {
  if (typeof document !== "undefined") document.documentElement.classList.toggle("layer-open", stack.length > 0);
}

/** Registra un cierre. Devuelve la función para quitarlo (úsala como limpieza de $effect). */
export function onBack(close) {
  const entry = { close };
  stack.push(entry);
  markLayers();
  return () => {
    const i = stack.lastIndexOf(entry);
    if (i >= 0) stack.splice(i, 1);
    markLayers();
  };
}

/** Qué hacer cuando no hay nada abierto (por ejemplo, volver a la pestaña Motores). */
export function setBackFallback(fn) {
  fallback = fn;
}

let lastBack = 0;
export function handleBack() {
  // Evita cerrar dos capas con un solo gesto (algunos móviles mandan el evento doble).
  const now = Date.now();
  if (now - lastBack < 180) return true;
  lastBack = now;
  const top = stack[stack.length - 1];
  if (top) {
    try {
      top.close();
    } catch {
      stack.pop();
    }
    return true;
  }
  return Boolean(fallback());
}

if (typeof window !== "undefined") {
  window.__fvBack = handleBack;
  // En el navegador (pruebas) la tecla Escape hace lo mismo.
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") handleBack();
  });
}
