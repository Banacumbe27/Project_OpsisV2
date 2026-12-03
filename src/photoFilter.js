export function toneCurve(edit = {}) {
  const highlights = (Number(edit.highlights) || 0) / 100
  const shadows = (Number(edit.shadows) || 0) / 100
  return Array.from({ length: 65 }, (_, i) => {
    const x = i / 64
    return Math.max(0, Math.min(1, x + highlights * x * x * (1 - x) * 1.5 + shadows * x * (1 - x) * (1 - x) * 1.5)).toFixed(5)
  }).join(' ')
}
export function photoFilter(edit, filterId) {
  const temperature = Math.max(-100, Math.min(100, Number(edit.temperature) || 0))
  const amount = Math.abs(temperature) / 100
  const exposure = Math.pow(2, (Number(edit.exposure) || 0) / 100)
  const vibrance = 1 + (Number(edit.vibrance) || 0) / 200
  return `url(#${filterId}) brightness(${(edit.brightness ?? 100) * exposure}%) contrast(${edit.contrast ?? 100}%) saturate(${(edit.saturation ?? 100) * vibrance}%) sepia(${amount * 0.5}) saturate(${1 + amount * 0.6}) hue-rotate(${temperature < 0 ? 180 * amount : -15 * amount}deg)`
}
