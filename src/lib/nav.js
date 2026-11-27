// Capas (pantallas encima de las pestañas) usando el "shallow routing" de SvelteKit,
// así el botón atrás de Android las cierra con su animación.
import { pushState } from "$app/navigation";
import { page } from "$app/state";

/** Abre una capa: { layer: "engine", path } | { layer: "gbmod", id } | { layer: "import" } */
export function openLayer(state) {
  pushState("", state);
}

export function closeLayer() {
  if (page.state?.layer) history.back();
}

export function currentLayer() {
  return page.state?.layer ? page.state : null;
}
