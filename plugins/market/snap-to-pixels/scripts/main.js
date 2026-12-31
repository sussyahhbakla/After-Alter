import { app, CompItem } from "bae";

// The layers to work on: those given by path (agents), else the selected ones, top to bottom.
function chosen(args, least = 1) {
  const paths = args?.layers ?? [];
  const layers = paths.length
    ? paths.map((path) => app.project.layerByPath(path))
    : [...(composition().selectedLayers ?? [])];
  if (layers.length < least) {
    throw new Error(least > 1 ? `Select at least ${least} layers.` : "Select a layer first.");
  }
  return layers.sort((a, b) => a.index - b.index);
}

function composition() {
  const comp = app.project.activeItem;
  if (!(comp instanceof CompItem)) throw new Error("Open a composition first.");
  return comp;
}

function snap(args, size) {
  if (!(size > 0)) throw new Error("The size of the grid has to be larger than 0.");
  const comp = args?.layers?.length ? null : composition();
  const some = !comp || comp.selectedLayers.length > 0;
  const layers = some ? chosen(args) : Array.from({ length: comp.numLayers }, (_, i) => comp.layer(i + 1));
  const round = (v) => v.map((x) => Math.round(x / size) * size);
  let moved = 0;
  for (const layer of layers) {
    const position = layer.position;
    // (Locked, or its dimensions are apart: it stays.)
    if (layer.locked || !position || position.dimensionsSeparated) continue;
    let changed = false;
    const put = (now, set) => {
      const to = round(now);
      if (to.some((x, i) => x !== now[i])) {
        set(to);
        changed = true;
      }
    };
    if (position.numKeys) {
      for (let i = 1; i <= position.numKeys; i++) {
        put(position.keyValue(i), (to) => position.setValueAtKey(i, to));
      }
    } else {
      put(position.valueAtTime(0, true), (to) => position.setValue(to));
    }
    if (changed) moved += 1;
  }
  return { moved };
}

export const pixels = (args) => snap(args, args?.size ?? 1);
export const grid = (args) => snap(args, args?.size ?? 10);
