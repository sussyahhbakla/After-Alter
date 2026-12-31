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

function shift(layers, offset) {
  layers.forEach((layer, n) => {
    const by = offset(n);
    if (by) layer.startTime += by * layer.containingComp.frameDuration;
  });
  return { moved: layers.length };
}

export function down(args) {
  const frames = args?.frames ?? 1;
  return shift(chosen(args, 2), (n) => n * frames);
}

export function up(args) {
  const layers = chosen(args, 2);
  const frames = args?.frames ?? 1;
  return shift(layers, (n) => (layers.length - 1 - n) * frames);
}

export function random(args) {
  const most = args?.frames ?? 12;
  return shift(chosen(args, 2), () => Math.floor(Math.random() * (most + 1)));
}
