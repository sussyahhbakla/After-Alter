import { app, CompItem } from "bae";

export function number() {
  const comp = app.project.activeItem;
  if (!(comp instanceof CompItem)) throw new Error("Open a composition first.");
  const layers = [...comp.selectedLayers].sort((a, b) => a.index - b.index);
  if (!layers.length) throw new Error("Select a layer first.");
  layers.forEach((layer, n) => { layer.name = String(n + 1); });
  return { named: layers.length };
}
