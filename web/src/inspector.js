import { formatMs } from "./telemetry.js";

const FORMATS = ["markdown", "html", "json", "ghost"];

export function createInspector(root, controller, telemetry) {
  const formatSelect = root.querySelector("#inspector-format");
  const latencyLast = root.querySelector("#inspector-latency-last");
  const latencyHandle = root.querySelector("#inspector-latency-handle");
  const latencyAvg = root.querySelector("#inspector-latency-avg");
  const latencyP95 = root.querySelector("#inspector-latency-p95");
  const latencyMax = root.querySelector("#inspector-latency-max");
  const output = root.querySelector("#inspector-output");
  let format = FORMATS.includes(formatSelect.value) ? formatSelect.value : "markdown";
  let frame = 0;

  formatSelect.addEventListener("change", () => {
    format = formatSelect.value;
    renderOutput();
  });

  function renderLatency() {
    const stats = telemetry.stats();
    if (!stats) {
      latencyLast.textContent = "—";
      latencyHandle.textContent = "—";
      latencyAvg.textContent = "—";
      latencyP95.textContent = "—";
      latencyMax.textContent = "—";
      return;
    }
    latencyLast.textContent = formatMs(stats.last);
    latencyHandle.textContent = formatMs(stats.handle);
    latencyAvg.textContent = formatMs(stats.avg);
    latencyP95.textContent = formatMs(stats.p95);
    latencyMax.textContent = formatMs(stats.max);
  }

  function renderOutput() {
    let text = controller.exportDoc(format);
    if (format === "json") {
      try { text = JSON.stringify(JSON.parse(text), null, 2); } catch { /* keep raw */ }
    }
    output.textContent = text;
    output.dataset.format = format;
  }

  function update() {
    renderLatency();
    renderOutput();
  }

  function schedule(afterPaint) {
    if (frame) cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      frame = 0;
      afterPaint?.();
      update();
    });
  }

  update();
  return { update, schedule, get format() { return format; } };
}
