import { app, CompItem, PropertyType } from "bae";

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

const LOOP = /^loopOut\("(cycle|pingpong)"\);?$/;

// Every property below `group` that `wanted` says yes to.
function* properties(group, wanted) {
  for (let i = 1; i <= group.numProperties; i++) {
    const property = group.property(i);
    if (!property) continue;
    if (property.propertyType !== PropertyType.PROPERTY) yield* properties(property, wanted);
    else if (wanted(property)) yield property;
  }
}

function loop(args, how) {
  const layers = chosen(args);
  let looped = 0;
  const wanted = (p) => p.numKeys > 1 && p.canSetExpression && (!p.expression || LOOP.test(p.expression));
  for (const layer of layers) {
    for (const property of properties(layer, wanted)) {
      property.expression = `loopOut("${how}")`;
      looped += 1;
    }
  }
  if (!looped) throw new Error("The selected layers have no property with at least two keyframes.");
  return { looped };
}

export const cycle = (args) => loop(args, "cycle");
export const pingPong = (args) => loop(args, "pingpong");

export function stop(args) {
  let stopped = 0;
  for (const layer of chosen(args)) {
    for (const property of properties(layer, (p) => LOOP.test(p.expression || ""))) {
      property.expression = "";
      stopped += 1;
    }
  }
  return { stopped };
}
