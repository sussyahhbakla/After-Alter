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

export function make(args) {
  const layers = chosen(args);
  const comp = layers[0].containingComp;
  // The topmost parents of the selected layers, each once.
  const roots = [];
  for (let layer of layers) {
    while (layer.parent) layer = layer.parent;
    if (!roots.some((r) => r.index === layer.index)) roots.push(layer);
  }
  const at = roots.map((layer) => layer.position.valueAtTime(comp.time, false));
  const middle = (i) => {
    const all = at.map((p) => p[i] ?? 0);
    return (Math.min(...all) + Math.max(...all)) / 2;
  };
  const start = Math.min(...layers.map((l) => l.inPoint));
  const end = Math.max(...layers.map((l) => l.outPoint));
  const control = comp.layers.addNull(comp.duration);
  control.name = args?.name ?? "Controller";
  if (roots.some((layer) => layer.threeDLayer)) {
    control.threeDLayer = true;
    control.position.setValue([middle(0), middle(1), middle(2)]);
  } else {
    control.position.setValue([middle(0), middle(1)]);
  }
  control.inPoint = start;
  control.outPoint = end;
  for (const layer of roots) layer.parent = control;
  return { parented: roots.length, controller: control.name };
}
