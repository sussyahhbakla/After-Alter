import { app, CompItem, KeyframeEase } from "bae";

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

const EASE = [new KeyframeEase(0, 33.333)];

// Keys from `from` to `to` (seconds) instead of those there: `a` at the first, `b` at the last.
function ramp(opacity, from, to, a, b) {
  for (let i = opacity.numKeys; i >= 1; i--) {
    const t = opacity.keyTime(i);
    if (t > from - 1e-6 && t < to + 1e-6) opacity.removeKey(i);
  }
  opacity.setValueAtTime(from, a);
  opacity.setValueAtTime(to, b);
  for (const t of [from, to]) opacity.setTemporalEaseAtKey(opacity.nearestKeyIndex(t), EASE, EASE);
}

function fade(args, atStart, atEnd) {
  const layers = chosen(args);
  for (const layer of layers) {
    const comp = layer.containingComp;
    const frames = args?.frames ?? Math.round(comp.frameRate / 2);
    // (A short layer has room for less.)
    const room = (layer.outPoint - layer.inPoint) / (atStart && atEnd ? 2 : 1);
    const long = Math.min(frames * comp.frameDuration, room - comp.frameDuration);
    if (long <= 0) throw new Error(`"${layer.name}" is too short to fade.`);
    const opacity = layer.opacity;
    const start = opacity.valueAtTime(layer.inPoint + long, true);
    const last = layer.outPoint - comp.frameDuration;
    const end = opacity.valueAtTime(last - long, true);
    if (atStart) ramp(opacity, layer.inPoint, layer.inPoint + long, 0, start);
    if (atEnd) ramp(opacity, last - long, last, end, 0);
  }
  return { faded: layers.length };
}

export const both = (args) => fade(args, true, true);
export const fadeIn = (args) => fade(args, true, false);
export const fadeOut = (args) => fade(args, false, true);
