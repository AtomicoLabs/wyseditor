import { loadEngine } from "./session.js";
import { EditorController, EditorView } from "./editor.js";
import { createTelemetry } from "./telemetry.js";
import { createInspector } from "./inspector.js";

const { WysSession } = await loadEngine();
const session = new WysSession();
const controller = new EditorController(session);
const view = new EditorView(document.getElementById("editor"), controller);
const telemetry = createTelemetry();
const inspector = createInspector(document.getElementById("inspector"), controller, telemetry);

view.telemetry = telemetry;
view.onAfterReload = () => inspector.schedule(() => telemetry.markPaint());

window.wys = { controller, view, session, telemetry, inspector };

const toolbar = document.getElementById("toolbar");
toolbar.addEventListener("mousedown", (event) => {
  if (event.target.closest("button")) event.preventDefault();
});
toolbar.addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button) return;
  if (button.dataset.theme) {
    document.body.classList.toggle("inverted");
    controller.theme = document.body.classList.contains("inverted") ? "inverted" : "standard";
    return;
  }
  view.syncFromDom();
  const cmd = button.dataset.cmd;
  if (cmd === "bold" || cmd === "italic") controller.toggleMark(cmd);
  else if (cmd === "heading") controller.setBlock("heading", 1);
  else if (cmd === "quote") controller.setBlock("quote");
  else if (cmd === "bulletList") controller.setBlock("bulletList");
  else if (cmd === "orderedList") controller.setBlock("orderedList");
  else if (cmd === "task") controller.setBlock("taskList");
  else if (cmd === "undo") controller.undo();
  else if (cmd === "redo") controller.redo();
  view.reload();
  view.element.focus();
});
