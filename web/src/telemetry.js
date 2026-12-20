export function createTelemetry(limit = 60) {
  const samples = [];
  let inputAt = 0;
  let handledAt = 0;

  return {
    markInput() {
      if (!inputAt) inputAt = performance.now();
    },
    markHandled() {
      if (inputAt) handledAt = performance.now();
    },
    markPaint() {
      if (!inputAt) return null;
      const now = performance.now();
      const sample = {
        handle: (handledAt || now) - inputAt,
        paint: now - inputAt,
      };
      samples.push(sample);
      if (samples.length > limit) samples.shift();
      inputAt = 0;
      handledAt = 0;
      return sample;
    },
    stats() {
      if (!samples.length) return null;
      const paints = samples.map((sample) => sample.paint);
      const last = samples[samples.length - 1];
      const avg = paints.reduce((sum, value) => sum + value, 0) / paints.length;
      const sorted = [...paints].sort((a, b) => a - b);
      const p95 = sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * 0.95))];
      return {
        last: last.paint,
        handle: last.handle,
        avg,
        max: sorted[sorted.length - 1],
        p95,
        count: samples.length,
      };
    },
  };
}

export function formatMs(value) {
  return `${value.toFixed(1)} ms`;
}
