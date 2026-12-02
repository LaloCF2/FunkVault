// Favoritos de Explorar (LaloCF Ports y GameBanana), guardados en el celular.
import { load, save } from "./api.js";
import { haptic } from "./haptics.js";
import { toast } from "./store.svelte.js";

export const favs = $state({ list: load("favorites", []) });

const keyOf = (source, id) => `${source}:${id}`;

export function isFav(source, id) {
  const k = keyOf(source, id);
  return favs.list.some((f) => f.key === k);
}

/** item: { source: "ports"|"gb", id, title, img, sub } */
export function toggleFav(item) {
  const k = keyOf(item.source, item.id);
  if (favs.list.some((f) => f.key === k)) {
    favs.list = favs.list.filter((f) => f.key !== k);
    toast(`Quitado de favoritos`);
  } else {
    favs.list = [{ key: k, ...item, at: Date.now() }, ...favs.list].slice(0, 300);
    haptic("confirm");
    toast(`Guardado en favoritos`);
  }
  save("favorites", favs.list);
}
