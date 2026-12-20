import init, { WysSession, import_doc, roundtrip } from "../pkg/wys_wasm.js";

let ready;

export async function loadEngine() {
  if (!ready) ready = init();
  await ready;
  return { WysSession, import_doc, roundtrip };
}

export function parseState(json) {
  return JSON.parse(json);
}
