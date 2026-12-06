export function normalizeEdit(edit = {}) {
  if (edit.tint == null && edit.temperature != null) return { ...edit, tint: edit.temperature, temperature: 0 }
  return edit
}
export function toneCurve(edit = {}, channel = 'r') {
  edit = normalizeEdit(edit)
  const highlights = (Number(edit.highlights) || 0) / 100
  const shadows = (Number(edit.shadows) || 0) / 100
  const temperature = Math.max(-100, Math.min(100, Number(edit.temperature) || 0)) / 100
  const tint = Math.max(-100, Math.min(100, Number(edit.tint) || 0)) / 100
  // Warmth balances red against blue; tint balances green against magenta.
  const gain = Math.exp((channel === 'r' ? 0.35 * temperature + 0.11 * tint : channel === 'b' ? -0.35 * temperature + 0.11 * tint : -0.22 * tint))
  return Array.from({ length: 65 }, (_, i) => {
    const x = i / 64
    const tone = Math.max(0, Math.min(1, x + highlights * x * x * (1 - x) * 1.5 + shadows * x * (1 - x) * (1 - x) * 1.5))
    return Math.max(0, Math.min(1, tone * gain)).toFixed(5)
  }).join(' ')
}
export function photoFilter(edit, filterId) {
  const exposure = Math.pow(2, (Number(edit.exposure) || 0) / 100)
  const vibrance = 1 + (Number(edit.vibrance) || 0) / 200
  return `url(#${filterId}) brightness(${(edit.brightness ?? 100) * exposure}%) contrast(${edit.contrast ?? 100}%) saturate(${(edit.saturation ?? 100) * vibrance}%)`
}
