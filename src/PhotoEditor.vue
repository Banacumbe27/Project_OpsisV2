<script setup>
import { reactive, ref, computed, watch, onMounted, onBeforeUnmount } from 'vue'
import { photoFilter, toneCurve, normalizeEdit } from './photoFilter'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'
import { invoke } from '@tauri-apps/api/core'
const props = defineProps({ photo: { type: Object, required: true }, initial: { type: Object, default: null } })
const emit = defineEmits(['cancel', 'save'])
const defaults = () => ({ brightness: 100, contrast: 100, saturation: 100, temperature: 0, tint: 0, highlights: 0, shadows: 0, exposure: 0, vibrance: 0, rotation: 0, flip: false, flipVertical: false, cropTop: 0, cropRight: 0, cropBottom: 0, cropLeft: 0 })
const values = reactive(defaults())
const activeTab = ref('filters')
const adjustmentKeys = ['brightness', 'contrast', 'saturation', 'temperature', 'tint', 'highlights', 'shadows', 'exposure', 'vibrance']
const presets = [
  { name: 'Original', adjustments: {} },
  { name: 'Vivid', adjustments: { saturation: 120, contrast: 112, vibrance: 25 } },
  { name: 'Lively', adjustments: { brightness: 104, shadows: 25, vibrance: 22, saturation: 105 } },
  { name: 'Warm', adjustments: { temperature: 25, highlights: -12 } },
  { name: 'Cool', adjustments: { temperature: -25, saturation: 94 } },
  { name: 'Soft', adjustments: { contrast: 88, shadows: 22, highlights: -18 } },
  { name: 'B&W', adjustments: { saturation: 0, contrast: 105 } },
  { name: 'B&W Dramatic', adjustments: { saturation: 0, contrast: 125, shadows: -25 } },
]
function presetValues(preset) { const base = defaults(); return Object.fromEntries(adjustmentKeys.map(key => [key, preset.adjustments[key] ?? base[key]])) }
function applyPreset(preset) { Object.assign(values, presetValues(preset)) }
const selectedPreset = computed(() => presets.find(preset => { const settings = presetValues(preset); return adjustmentKeys.every(key => values[key] === settings[key]) })?.name || 'Custom')

watch(() => props.photo.path, () => Object.assign(values, defaults(), normalizeEdit(props.initial || {})), { immediate: true })
const flipMenu = ref(null)
const saveMenu = ref(null)
function closeOutsideMenus(event) {
  for (const menu of [flipMenu.value, saveMenu.value]) if (menu?.open && !menu.contains(event.target)) menu.open = false
}
onMounted(() => document.addEventListener('pointerdown', closeOutsideMenus))
onBeforeUnmount(() => document.removeEventListener('pointerdown', closeOutsideMenus))
const imageFrame = ref(null)
const previewArea = ref(null)
const imageSize = reactive({ width: 1, height: 1 })
const frameSize = reactive({ width: 1, height: 1 })
let resizeObserver
function fitImage() {
  if (!previewArea.value) return
  const style = getComputedStyle(previewArea.value)
  const width = Math.max(1, previewArea.value.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight))
  const height = Math.max(1, previewArea.value.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom))
  const rotated = values.rotation % 180 !== 0
  const scale = Math.min(width / (rotated ? imageSize.height : imageSize.width), height / (rotated ? imageSize.width : imageSize.height))
  frameSize.width = imageSize.width * scale; frameSize.height = imageSize.height * scale
}
function imageLoaded(event) { imageSize.width = event.target.naturalWidth; imageSize.height = event.target.naturalHeight; fitImage() }
onMounted(() => { resizeObserver = new ResizeObserver(fitImage); if (previewArea.value) resizeObserver.observe(previewArea.value) })
onBeforeUnmount(() => resizeObserver?.disconnect())
watch(() => values.rotation, fitImage)
const cropZoom = ref(1)
const lastPointer = ref(null)
let gestureZoom = 1
function zoomAt(value, point) {
  const next = Math.max(1, Math.min(4, value)), frame = imageFrame.value
  if (frame && point) {
    const rect = frame.getBoundingClientRect(), angle = -values.rotation * Math.PI / 180
    const dx = point.x - (rect.left + rect.width / 2), dy = point.y - (rect.top + rect.height / 2)
    let x = dx * Math.cos(angle) - dy * Math.sin(angle), y = dx * Math.sin(angle) + dy * Math.cos(angle)
    if (values.flip) x = -x
    if (values.flipVertical) y = -y
    x = x / frame.offsetWidth * 100; y = y / frame.offsetHeight * 100
    const ratio = next / cropZoom.value
    imageOffset.x = x - (x - imageOffset.x) * ratio; imageOffset.y = y - (y - imageOffset.y) * ratio
  }
  cropZoom.value = next; limitOffset()
}
function cropWheel(event) {
  event.preventDefault()
  if (event.ctrlKey || event.metaKey) { zoomAt(cropZoom.value * Math.exp(-event.deltaY * 0.01), { x: event.clientX, y: event.clientY }); return }
  const frame = imageFrame.value
  if (!frame) return
  const angle = -values.rotation * Math.PI / 180
  let x = event.deltaX * Math.cos(angle) - event.deltaY * Math.sin(angle)
  let y = event.deltaX * Math.sin(angle) + event.deltaY * Math.cos(angle)
  if (values.flip) x = -x
    if (values.flipVertical) y = -y
  imageOffset.x -= x / frame.offsetWidth * 100
  imageOffset.y -= y / frame.offsetHeight * 100
  limitOffset()
}
function cropKey(event) {
  if (event.key === 'Escape') { event.preventDefault(); event.stopImmediatePropagation(); if (showDiscard.value) showDiscard.value = false; else requestCancel(); return }
  if (!(event.metaKey || event.ctrlKey) || !['+', '=', '-', '_', '0'].includes(event.key)) return
  event.preventDefault(); event.stopImmediatePropagation()
  zoomAt(event.key === '0' ? 1 : cropZoom.value * (event.key === '-' || event.key === '_' ? 0.8 : 1.25), lastPointer.value)
}
function gestureStart(event) { event.preventDefault(); gestureZoom = cropZoom.value }
function gestureChange(event) { event.preventDefault(); zoomAt(gestureZoom * event.scale, { x: event.clientX, y: event.clientY }) }
onMounted(() => window.addEventListener('keydown', cropKey, true))
onBeforeUnmount(() => window.removeEventListener('keydown', cropKey, true))
const imageOffset = reactive({ x: 0, y: 0 })
function limitOffset() {
  const z = cropZoom.value
  imageOffset.x = Math.max(100 - values.cropRight - 50 - z * 50, Math.min(values.cropLeft - 50 + z * 50, imageOffset.x))
  imageOffset.y = Math.max(100 - values.cropBottom - 50 - z * 50, Math.min(values.cropTop - 50 + z * 50, imageOffset.y))
}
function panImage(event) {
  if (event.button !== 0) return
  event.preventDefault()
  const frame = imageFrame.value, rect = frame.getBoundingClientRect(), angle = -values.rotation * Math.PI / 180
  const origin = { x: event.clientX, y: event.clientY, ox: imageOffset.x, oy: imageOffset.y }
  const move = e => {
    const dx = e.clientX - origin.x, dy = e.clientY - origin.y
    let x = dx * Math.cos(angle) - dy * Math.sin(angle), y = dx * Math.sin(angle) + dy * Math.cos(angle)
    if (values.flip) x = -x
    if (values.flipVertical) y = -y
    imageOffset.x = origin.ox + x / frame.offsetWidth * 100; imageOffset.y = origin.oy + y / frame.offsetHeight * 100
    limitOffset()
  }
  const end = () => { window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', end); window.removeEventListener('pointercancel', end) }
  window.addEventListener('pointermove', move); window.addEventListener('pointerup', end); window.addEventListener('pointercancel', end)
}
watch(cropZoom, limitOffset)
function dragCrop(event, corner) {
  event.preventDefault()
  const frame = imageFrame.value
  const rect = frame.getBoundingClientRect()
  const width = frame.offsetWidth, height = frame.offsetHeight
  const angle = -values.rotation * Math.PI / 180
  const move = e => {
    const dx = e.clientX - (rect.left + rect.width / 2), dy = e.clientY - (rect.top + rect.height / 2)
    let x = dx * Math.cos(angle) - dy * Math.sin(angle), y = dx * Math.sin(angle) + dy * Math.cos(angle)
    if (values.flip) x = -x
    if (values.flipVertical) y = -y
    x = Math.max(0, Math.min(100, (x / width + 0.5) * 100))
    y = Math.max(0, Math.min(100, (y / height + 0.5) * 100))
    if (corner.includes('left')) values.cropLeft = Math.max(0, Math.min(x, 95 - values.cropRight))
    if (corner.includes('right')) values.cropRight = Math.max(0, Math.min(100 - x, 95 - values.cropLeft))
    if (corner.includes('top')) values.cropTop = Math.max(0, Math.min(y, 95 - values.cropBottom))
    if (corner.includes('bottom')) values.cropBottom = Math.max(0, Math.min(100 - y, 95 - values.cropTop))
    limitOffset()
  }
  const end = () => { window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', end); window.removeEventListener('pointercancel', end) }
  window.addEventListener('pointermove', move); window.addEventListener('pointerup', end); window.addEventListener('pointercancel', end)
}
function resetCrop() { values.cropTop = 0; values.cropRight = 0; values.cropBottom = 0; values.cropLeft = 0; cropZoom.value = 1; imageOffset.x = 0; imageOffset.y = 0 }
function cropValues() {
  const z = cropZoom.value, x = imageOffset.x, y = imageOffset.y
  const left = (values.cropLeft - 50 - x) / z + 50, right = (100 - values.cropRight - 50 - x) / z + 50
  const top = (values.cropTop - 50 - y) / z + 50, bottom = (100 - values.cropBottom - 50 - y) / z + 50
  return { ...values, cropLeft: left, cropRight: 100 - right, cropTop: top, cropBottom: 100 - bottom }
}
const showDiscard = ref(false)
function requestCancel() {
  const current = cropValues(), original = { ...defaults(), ...normalizeEdit(props.initial || {}) }
  const changed = Object.keys(defaults()).some(key => typeof current[key] === 'number' ? Math.abs(current[key] - original[key]) > 0.0001 : current[key] !== original[key])
  if (changed) showDiscard.value = true
  else emit('cancel')
}
function save() { emit('save', cropValues()) }
const exportError = ref('')
const exporting = ref(false)
async function exportImage() {
  exportError.value = ''
  try {
    const path = await saveDialog({ defaultPath: `${props.photo.name.replace(/\.[^.]+$/, '')}-edited.png`, filters: [{ name: 'PNG image', extensions: ['png'] }] })
    if (!path) return
    exporting.value = true
    const edit = cropValues(), img = imageFrame.value.querySelector('img')
    const width = img.naturalWidth, height = img.naturalHeight
    const x = Math.max(0, Math.round(width * edit.cropLeft / 100)), y = Math.max(0, Math.round(height * edit.cropTop / 100))
    const w = Math.max(1, Math.round(width * (100 - edit.cropRight) / 100) - x), h = Math.max(1, Math.round(height * (100 - edit.cropBottom) / 100) - y)
    const source = document.createElement('canvas'); source.width = w; source.height = h
    const ctx = source.getContext('2d', { willReadFrequently: true }); ctx.drawImage(img, x, y, w, h, 0, 0, w, h)
    const pixels = ctx.getImageData(0, 0, w, h), curves = ['r', 'g', 'b'].map(channel => toneCurve(edit, channel).split(' ').map(Number))
    for (let i = 0; i < pixels.data.length; i += 4) for (let c = 0; c < 3; c++) { const curve = curves[c], v = pixels.data[i + c] / 255 * 64, n = Math.floor(v); pixels.data[i + c] = 255 * (curve[n] + (curve[Math.min(64, n + 1)] - curve[n]) * (v - n)) }
    ctx.putImageData(pixels, 0, 0)
    const output = document.createElement('canvas'), rotated = edit.rotation % 180 !== 0
    output.width = rotated ? h : w; output.height = rotated ? w : h
    const out = output.getContext('2d'); out.translate(output.width / 2, output.height / 2); out.rotate(edit.rotation * Math.PI / 180); out.scale(edit.flip ? -1 : 1, edit.flipVertical ? -1 : 1)
    out.filter = photoFilter(edit, 'editor-tone').replace('url(#editor-tone) ', '')
    out.drawImage(source, -w / 2, -h / 2)
    const blob = await new Promise(resolve => output.toBlob(resolve, 'image/png'))
    if (!blob) throw new Error('Could not encode image')
    await invoke('export_edited_png', { path, bytes: Array.from(new Uint8Array(await blob.arrayBuffer())) })
  } catch (error) { exportError.value = String(error) }
  finally { exporting.value = false }
}
</script>
<template>
  <div class="editor" role="dialog" aria-modal="true" aria-label="Edit photo">
    <svg width="0" height="0" aria-hidden="true" class="tone-filter"><filter id="editor-tone" color-interpolation-filters="sRGB"><feComponentTransfer><feFuncR type="table" :tableValues="toneCurve(values, 'r')"/><feFuncG type="table" :tableValues="toneCurve(values, 'g')"/><feFuncB type="table" :tableValues="toneCurve(values, 'b')"/></feComponentTransfer></filter></svg><div class="editor-workspace"><div class="editor-toolbar"><div class="toolbar-left"><button type="button" @click="requestCancel">Cancel</button><button type="button" @click="Object.assign(values, defaults()); cropZoom = 1; imageOffset.x = 0; imageOffset.y = 0">Revert to original</button></div><div class="toolbar-center"><button type="button" class="rotate-button" aria-label="Rotate counterclockwise" title="Rotate counterclockwise" @click="values.rotation = (values.rotation + 270) % 360"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3.5" y="9" width="14" height="14" rx="1.5"/><path d="M21 10V8a5 5 0 0 0-5-5h-2"/><path d="m16 1-2.5 2 2.5 2"/></svg></button><details ref="flipMenu" class="flip-menu"><summary>Flip <span aria-hidden="true">⌄</span></summary><div class="flip-options"><button type="button" @click="values.rotation % 180 ? values.flipVertical = !values.flipVertical : values.flip = !values.flip"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="M12 3v18"/></svg>Flip horizontal</button><button type="button" @click="values.rotation % 180 ? values.flip = !values.flip : values.flipVertical = !values.flipVertical"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="5" y="3" width="14" height="18" rx="2"/><path d="M3 12h18"/></svg>Flip vertical</button></div></details><button type="button" @click="resetCrop">Reset crop</button></div><details ref="saveMenu" class="save-menu"><summary>Save <span aria-hidden="true">⌄</span></summary><div class="save-options"><button type="button" @click="save">Gallery only</button><button type="button" :disabled="exporting" @click="exportImage">{{ exporting ? 'Exporting…' : 'Export' }}</button></div></details></div><div ref="previewArea" class="editor-preview" @wheel="cropWheel" @pointermove="lastPointer = { x: $event.clientX, y: $event.clientY }" @gesturestart="gestureStart" @gesturechange="gestureChange" @gestureend.prevent><div ref="imageFrame" class="crop-frame" :style="{ width: `${frameSize.width}px`, height: `${frameSize.height}px`, transform: `rotate(${values.rotation}deg) scaleX(${values.flip ? -1 : 1}) scaleY(${values.flipVertical ? -1 : 1})` }"><img crossorigin="anonymous" :src="photo.url" :alt="photo.name" @load="imageLoaded" draggable="false" @pointerdown="panImage" :style="{ transform: `translate(${imageOffset.x}%, ${imageOffset.y}%) scale(${cropZoom})`, filter: photoFilter(values, 'editor-tone') }"><div class="crop-selection" :style="{ top: `${values.cropTop}%`, right: `${values.cropRight}%`, bottom: `${values.cropBottom}%`, left: `${values.cropLeft}%` }"><button v-for="corner in ['top-left', 'top-right', 'bottom-left', 'bottom-right']" :key="corner" type="button" :class="['crop-handle', corner]" :aria-label="`Drag ${corner} crop handle`" @pointerdown="dragCrop($event, corner)"></button></div></div></div></div>
    <aside><div class="editor-panel-header"><h2>Edit photo</h2><div class="editor-tabs" role="tablist" aria-label="Photo editing"><button type="button" role="tab" :aria-selected="activeTab === 'filters'" :class="{ active: activeTab === 'filters' }" @click="activeTab = 'filters'">Filters</button><button type="button" role="tab" :aria-selected="activeTab === 'adjust'" :class="{ active: activeTab === 'adjust' }" @click="activeTab = 'adjust'">Adjust</button></div></div><div class="editor-panel-body"><p v-if="exportError" role="alert">Export failed: {{ exportError }}</p><div v-if="activeTab === 'adjust'"><div v-for="key in ['brightness', 'contrast', 'saturation']" :key="key" class="adjustment"><div class="adjustment-heading"><label :for="`edit-${key}`">{{ key }}</label><button v-if="values[key] !== 100" type="button" class="adjustment-reset" :aria-label="`Reset ${key}`" :title="`Reset ${key}`" @click="values[key] = 100"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11a8 8 0 1 0 .2 4"/><path d="M20 4v7h-7"/></svg></button><span>{{ values[key] }}%</span></div><div class="slider-wrap"><input :id="`edit-${key}`" v-model.number="values[key]" :class="`slider-${key}`" type="range" min="0" max="200"><span class="slider-center" aria-hidden="true"></span></div></div><div v-for="key in ['highlights', 'shadows', 'exposure', 'vibrance']" :key="key" class="adjustment"><div class="adjustment-heading"><label :for="`edit-${key}`">{{ key }}</label><button v-if="values[key] !== 0" type="button" class="adjustment-reset" :aria-label="`Reset ${key}`" :title="`Reset ${key}`" @click="values[key] = 0"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11a8 8 0 1 0 .2 4"/><path d="M20 4v7h-7"/></svg></button><span>{{ values[key] > 0 ? '+' : '' }}{{ values[key] }}</span></div><div class="slider-wrap"><input :id="`edit-${key}`" v-model.number="values[key]" :class="`slider-${key}`" type="range" min="-100" max="100"><span class="slider-center" aria-hidden="true"></span></div></div><div class="adjustment"><div class="adjustment-heading"><label for="edit-temperature">Temperature</label><button v-if="values.temperature !== 0" type="button" class="adjustment-reset" aria-label="Reset temperature" title="Reset temperature" @click="values.temperature = 0"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11a8 8 0 1 0 .2 4"/><path d="M20 4v7h-7"/></svg></button><span>{{ values.temperature > 0 ? '+' : '' }}{{ values.temperature }}</span></div><div class="slider-wrap"><input id="edit-temperature" v-model.number="values.temperature" class="slider-temperature" type="range" min="-100" max="100" step="1"><span class="slider-center" aria-hidden="true"></span></div></div><div class="adjustment"><div class="adjustment-heading"><label for="edit-tint">Tint</label><button v-if="values.tint !== 0" type="button" class="adjustment-reset" aria-label="Reset tint" title="Reset tint" @click="values.tint = 0"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11a8 8 0 1 0 .2 4"/><path d="M20 4v7h-7"/></svg></button><span>{{ values.tint > 0 ? '+' : '' }}{{ values.tint }}</span></div><div class="slider-wrap"><input id="edit-tint" v-model.number="values.tint" class="slider-tint" type="range" min="-100" max="100" step="1"><span class="slider-center" aria-hidden="true"></span></div></div></div><div v-else class="preset-grid"><button v-for="(preset, index) in presets" :key="preset.name" type="button" class="preset-card" :class="{ selected: selectedPreset === preset.name }" :aria-pressed="selectedPreset === preset.name" @click="applyPreset(preset)"><svg width="0" height="0" class="tone-filter" aria-hidden="true"><filter :id="`preset-tone-${index}`" color-interpolation-filters="sRGB"><feComponentTransfer><feFuncR type="table" :tableValues="toneCurve(presetValues(preset), 'r')"/><feFuncG type="table" :tableValues="toneCurve(presetValues(preset), 'g')"/><feFuncB type="table" :tableValues="toneCurve(presetValues(preset), 'b')"/></feComponentTransfer></filter></svg><img :src="photo.url" alt="" :style="{ filter: photoFilter(presetValues(preset), `preset-tone-${index}`) }"><span>{{ preset.name }}</span></button><p v-if="selectedPreset === 'Custom'" class="custom-preset">Custom adjustments</p></div></div></aside>
    <div v-if="showDiscard" class="discard-backdrop" @click.self="showDiscard = false"><div class="discard-dialog" role="alertdialog" aria-modal="true" aria-labelledby="discard-title"><h2 id="discard-title">Save your changes?</h2><div class="discard-actions"><button type="button" @click="showDiscard = false">Cancel</button><button type="button" class="discard-button" @click="emit('cancel')">Discard changes</button><button type="button" @click="save">Save changes</button></div></div></div>
  </div>
</template>
<style scoped>
.editor-tabs{display:flex;gap:4px;border-bottom:1px solid #465047;margin-bottom:18px}.editor-tabs button{flex:1;border:0;border-radius:0;background:transparent;color:#a9b9ad;padding:10px}.editor-tabs button.active{color:#e7f3e9;box-shadow:inset 0 -2px #9fc7af}.preset-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}.editor .preset-card{padding:3px;background:transparent;border:1px solid transparent;text-align:left;min-width:0}.editor .preset-card.selected{border-color:#a9d1b2;background:#34463a}.preset-card img{display:block;width:100%;aspect-ratio:1;object-fit:cover;border-radius:4px}.preset-card span{display:block;padding:7px 4px 4px;font-size:12px}.custom-preset{grid-column:1/-1;color:#a9b9ad;font-size:12px}

.editor-toolbar{position:relative;min-height:62px}.toolbar-left{display:flex;align-items:center;gap:8px;margin-right:auto}.toolbar-center{position:absolute;left:50%;transform:translateX(-50%);display:flex;align-items:center;gap:8px}.discard-backdrop{position:fixed;inset:0;z-index:1200;display:grid;place-items:center;background:#000a}.discard-dialog{width:min(420px,calc(100vw - 32px));padding:24px;background:#252d27;border:1px solid #506255;border-radius:12px;box-shadow:0 16px 50px #0009}.discard-dialog h2{margin:0 0 10px;font-size:18px}.discard-dialog p{color:#b4c0b6;font-size:14px}.discard-actions .discard-button{background:#69343b;border-color:#a8656c;color:#ffe5e7}.discard-actions .discard-button:hover{background:#80424a}.discard-actions{display:flex;justify-content:flex-end;flex-wrap:wrap;gap:8px;margin-top:20px}@media(max-width:800px){.editor-toolbar{flex-wrap:wrap}.toolbar-center{position:static;transform:none;order:3;width:100%;justify-content:center}}

.save-menu{position:relative;margin-left:auto}.save-menu summary{display:flex;gap:8px;align-items:center;padding:8px 12px;border:1px solid #789981;border-radius:6px;background:#405b47;cursor:pointer;list-style:none;font-size:13px}.save-menu summary::-webkit-details-marker{display:none}.save-options{position:absolute;right:0;top:calc(100% + 6px);z-index:4;min-width:160px;padding:5px;border:1px solid #506255;border-radius:8px;background:#222a24;box-shadow:0 8px 24px #0008}.save-options button{display:block;width:100%;border:0;background:transparent;text-align:left;white-space:nowrap}.save-options button:hover:not(:disabled){background:#405447}.save-options button:disabled{opacity:.45;cursor:not-allowed}

.tone-filter{position:absolute;pointer-events:none}.slider-highlights{background:linear-gradient(90deg,#686e6a,#bdc3bd,#f3f4e5)}.slider-shadows{background:linear-gradient(90deg,#101713,#455149,#a8b5aa)}.slider-exposure{background:linear-gradient(90deg,#171d19,#77837a,#f0f1db)}.slider-vibrance{background:linear-gradient(90deg,#707a73,#9ba998,#d68e75)}

.slider-wrap{position:relative;margin-top:10px;height:20px;display:flex;align-items:center}.editor .slider-wrap input[type=range]{appearance:none;-webkit-appearance:none;width:100%;height:8px;margin:0;border:1px solid #ffffff30;border-radius:8px;outline:none;cursor:pointer}.slider-brightness{background:linear-gradient(90deg,#242825,#dce2dc)}.slider-contrast{background:linear-gradient(90deg,#777e78 0%,#919992 48%,#39423a 51%,#e4eae4 100%)}.slider-saturation{background:linear-gradient(90deg,#777e78,#8c9d91 35%,#7dbb8d 65%,#e5a359 82%,#d47e92)}.slider-tint{background:linear-gradient(90deg,#699978,#b2bcb7 50%,#bd81ae)}.slider-temperature{background:linear-gradient(90deg,#4f83b4,#b2bcb7 50%,#d39a54)}.slider-center{position:absolute;left:50%;top:7px;width:2px;height:6px;background:#1119;pointer-events:none;transform:translateX(-50%)}.editor .slider-wrap input::-webkit-slider-thumb{-webkit-appearance:none;appearance:none;width:18px;height:18px;border-radius:50%;background:#f4f5f2;border:1px solid #3a453c;box-shadow:0 1px 4px #0008;position:relative;z-index:1}.editor .slider-wrap input::-moz-range-thumb{width:16px;height:16px;border-radius:50%;background:#f4f5f2;border:1px solid #3a453c;box-shadow:0 1px 4px #0008}.editor .slider-wrap input:focus-visible{outline:2px solid #9fc7af;outline-offset:4px}

.flip-menu{position:relative}.flip-menu summary{display:flex;align-items:center;gap:8px;padding:8px 10px;border:1px solid #506255;border-radius:6px;background:#29372c;color:#edf1ed;font-size:13px;cursor:pointer;list-style:none}.flip-menu summary::-webkit-details-marker{display:none}.flip-options{position:absolute;top:calc(100% + 6px);left:0;z-index:3;min-width:180px;padding:5px;border:1px solid #506255;border-radius:8px;background:#222a24;box-shadow:0 8px 24px #0008}.flip-options button{width:100%;display:flex;align-items:center;gap:10px;border:0;background:transparent;text-align:left;white-space:nowrap}.flip-options button:hover{background:#405447}.flip-options svg{width:20px;height:20px;flex:none}

.editor-workspace{flex:1;min-width:0;min-height:0;display:flex;flex-direction:column}.editor-toolbar{display:flex;align-items:center;justify-content:center;gap:8px;padding:12px;border-bottom:1px solid #465047}.editor-workspace .editor-preview{min-height:0}.editor-toolbar button{font-size:13px}.editor-toolbar .rotate-button{display:grid;place-items:center;width:38px;height:36px;padding:6px}.rotate-button svg{width:23px;height:23px}

.adjustment{margin:22px 0}.adjustment-heading{display:flex;align-items:center;gap:8px;font-size:13px}.editor .adjustment-heading label{margin:0;text-transform:capitalize}.adjustment-heading span{margin-left:auto;color:#a9b9ad}.editor .adjustment-reset{display:grid;place-items:center;width:23px;height:23px;padding:3px;border:0;border-radius:4px;background:transparent;color:#a9c4ae}.adjustment-reset:hover{background:#354238}.adjustment-reset svg{width:16px;height:16px}

.editor{position:fixed;inset:0;z-index:1100;background:#131713;display:flex;color:#eef2ee}.editor-preview{flex:1;min-width:0;display:flex;align-items:center;justify-content:center;overflow:hidden;padding:70px}.crop-frame{position:relative;display:block;flex:none;line-height:0}.editor-preview img{display:block;width:100%;height:100%;object-fit:fill}.crop-selection{position:absolute;border:2px solid white;box-shadow:0 0 0 9999px #0008;line-height:normal;pointer-events:none}.crop-handle{position:absolute!important;width:24px;height:24px;padding:0!important;background:transparent!important;border:0!important;border-radius:0!important;pointer-events:auto;touch-action:none;cursor:nwse-resize!important}.crop-handle.top-left{left:-3px;top:-3px;border-left:4px solid white!important;border-top:4px solid white!important}.crop-handle.top-right{right:-3px;top:-3px;border-right:4px solid white!important;border-top:4px solid white!important;cursor:nesw-resize!important}.crop-handle.bottom-left{left:-3px;bottom:-3px;border-left:4px solid white!important;border-bottom:4px solid white!important;cursor:nesw-resize!important}.crop-handle.bottom-right{right:-3px;bottom:-3px;border-right:4px solid white!important;border-bottom:4px solid white!important}.crop-frame img{cursor:grab;touch-action:none;user-select:none}.crop-frame img:active{cursor:grabbing}.editor aside{display:flex;flex-direction:column;min-height:0;overflow:hidden;width:300px;flex:none;padding:0;background:#222722;border-left:1px solid #465047}.editor-panel-header{flex:none;padding:28px 28px 0}.editor-panel-body{min-height:0;flex:1;overflow-y:auto;padding:0 28px 28px}.editor h2{font-size:20px;margin:0 0 24px}.editor label{display:block;text-transform:capitalize;font-size:13px;margin:22px 0}.editor label span{float:right;color:#a9b9ad}.editor input{display:block;width:100%;margin-top:10px;accent-color:#9fc7af}.editor-actions{display:flex;gap:8px;flex-wrap:wrap;margin-top:20px}.editor button{background:#29372c;border:1px solid #506255;border-radius:6px;color:#edf1ed;padding:8px 10px;cursor:pointer}@media(max-width:700px){.editor{flex-direction:column}.editor aside{width:100%;max-height:50%;overflow:hidden}.editor-preview{padding:40px}}
</style>
