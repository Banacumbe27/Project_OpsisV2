<script setup>
import { ref, computed, nextTick, onMounted, onBeforeUnmount, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { confirm } from '@tauri-apps/plugin-dialog'
import PhotoEditor from './PhotoEditor.vue'
import { photoFilter, toneCurve } from './photoFilter'

const props = defineProps({ photos: { type: Array, default: () => [] }, settings: { type: Object, required: true }, readOnly: { type: Boolean, default: false }, objectTags: { type: Object, default: () => ({}) }, sceneTags: { type: Object, default: () => ({}) }, topK: { type: Number, default: 3 }, threshold: { type: Number, default: null } })
const emit = defineEmits(['photos-changed', 'search-tag', 'activity'])
const selected = ref(new Set())
const gridElement = ref(null)
let actionBusy = false
let anchor = null
function selectPhoto(event, photo) {
  event.currentTarget.focus({ preventScroll: true })
  const index = props.photos.findIndex(item => item.path === photo.path)
  const anchorIndex = props.photos.findIndex(item => item.path === anchor)
  if (event.shiftKey && anchorIndex !== -1) {
    selected.value = new Set(props.photos.slice(Math.min(anchorIndex, index), Math.max(anchorIndex, index) + 1).map(item => item.path))
  } else {
    selected.value = new Set([photo.path])
    anchor = photo.path
  }
}
watch(() => props.photos.map(photo => photo.path), paths => {
  const visible = new Set(paths)
  selected.value = new Set([...selected.value].filter(path => visible.has(path)))
  if (!visible.has(anchor)) anchor = null
})
const menu = ref(null)
const menuElement = ref(null)
const preview = ref(null)
const zoom = ref(1)
const previewCanvas = ref(null)
const pointer = ref(null)
let gestureStartZoom = 1
const pan = ref({ x: 0, y: 0 })
watch(() => preview.value?.path, () => { zoom.value = 1; pan.value = { x: 0, y: 0 } })
function changeZoom(value, point = null) {
  const next = Math.max(1, Math.min(5, value))
  if (next === 1) { zoom.value = 1; pan.value = { x: 0, y: 0 }; return }
  const rect = previewCanvas.value?.getBoundingClientRect()
  if (rect && point) {
    const x = point.x - (rect.left + rect.width / 2), y = point.y - (rect.top + rect.height / 2)
    const ratio = next / zoom.value
    pan.value = { x: x - (x - pan.value.x) * ratio, y: y - (y - pan.value.y) * ratio }
  }
  zoom.value = next
}
function previewWheel(event) {
  if (event.ctrlKey || event.metaKey) changeZoom(zoom.value * Math.exp(-event.deltaY * 0.01), { x: event.clientX, y: event.clientY })
  else if (zoom.value > 1) pan.value = { x: pan.value.x - event.deltaX, y: pan.value.y - event.deltaY }
}
function gestureStart(event) { event.preventDefault(); gestureStartZoom = zoom.value }
function gestureChange(event) { event.preventDefault(); changeZoom(gestureStartZoom * event.scale, { x: event.clientX, y: event.clientY }) }

function startPan(event) {
  if (zoom.value <= 1 || event.button !== 0) return
  event.preventDefault()
  const initial = { x: event.clientX, y: event.clientY, panX: pan.value.x, panY: pan.value.y }
  const update = e => { pan.value = { x: initial.panX + e.clientX - initial.x, y: initial.panY + e.clientY - initial.y } }
  const end = () => { window.removeEventListener('pointermove', update); window.removeEventListener('pointerup', end); window.removeEventListener('pointercancel', end) }
  window.addEventListener('pointermove', update); window.addEventListener('pointerup', end); window.addEventListener('pointercancel', end)
}
const editingPhoto = ref(false)
const photoEdits = ref(JSON.parse(localStorage.getItem('opsis-photo-edits') || '{}'))
function savePhotoEdits(values) { photoEdits.value = { ...photoEdits.value, [preview.value.path]: values }; localStorage.setItem('opsis-photo-edits', JSON.stringify(photoEdits.value)); editingPhoto.value = false }
function editStyle(photo) { const e = photoEdits.value[photo.path]; return e ? { filter: photoFilter(e, 'viewer-tone'), transform: `rotate(${e.rotation}deg) scaleX(${e.flip ? -1 : 1}) scaleY(${e.flipVertical ? -1 : 1})`, clipPath: `inset(${e.cropTop ?? 0}% ${e.cropRight ?? 0}% ${e.cropBottom ?? 0}% ${e.cropLeft ?? 0}%)` } : {} }
const previewIndex = computed(() => preview.value ? props.photos.findIndex(photo => photo.path === preview.value.path) : -1)
let previousBodyOverflow = null
watch(preview, value => {
  if (value && previousBodyOverflow === null) { previousBodyOverflow = document.body.style.overflow; document.body.style.overflow = 'hidden' }
  else if (!value && previousBodyOverflow !== null) { document.body.style.overflow = previousBodyOverflow; previousBodyOverflow = null }
}, { flush: 'sync' })
function navigatePreview(direction) {
  const index = previewIndex.value + direction
  if (previewIndex.value < 0 || index < 0 || index >= props.photos.length) return
  preview.value = props.photos[index]
  if (info.value) showInfo(preview.value)
}

const info = ref(null)
const infoObjects = computed(() => info.value ? (props.objectTags[info.value.photo.path] || []) : [])
const infoScenes = computed(() => {
  if (!info.value) return []
  const parents = { forest: 'nature', mountains: 'nature', sea: 'nature', beach: 'nature', desert: 'nature', city: 'urban', buildings: 'urban' }
  const labels = (props.sceneTags[info.value.photo.path] || []).slice(0, props.topK).filter(([, score]) => props.threshold == null || score >= props.threshold).flatMap(([label]) => [label, parents[label]].filter(Boolean))
  return [...new Set(labels)]
})
function searchTag(label, type) { info.value = null; preview.value = null; emit('search-tag', { label, type }) }
let trigger = null

async function showMenu(event, photo, fromViewer = false) {
  event.preventDefault()
  if (props.readOnly) return
  if (!fromViewer) trigger = event.currentTarget
  if (fromViewer || !selected.value.has(photo.path)) { selected.value = new Set([photo.path]); anchor = photo.path }
  const keyboard = event.type === 'keydown'
  const bounds = event.currentTarget.getBoundingClientRect()
  menu.value = { photo, fromViewer, x: keyboard ? bounds.left : event.clientX, y: keyboard ? bounds.bottom : event.clientY }
  await nextTick()
  if (!menu.value || !menuElement.value) return
  const rect = menuElement.value.getBoundingClientRect()
  menu.value.x = Math.max(8, Math.min(menu.value.x, window.innerWidth - rect.width - 8))
  menu.value.y = Math.max(8, Math.min(menu.value.y, window.innerHeight - rect.height - 8))
  menuElement.value.querySelector('button')?.focus()
}
function closeMenu(restore = false) {
  if (!menu.value) return
  menu.value = null
  if (restore) trigger?.focus()
}
function onPointer(event) { if (menu.value && !menuElement.value?.contains(event.target)) closeMenu() }
function onKey(event) {
  const focused = document.activeElement
  const onGrid = gridElement.value?.contains(focused) || menuElement.value?.contains(focused)
  if (!props.readOnly && !preview.value && !info.value && !editingPhoto.value && !actionBusy && onGrid && selected.value.size && !event.repeat && !event.altKey) {
    const isMac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent)
    const remove = isMac ? event.metaKey && !event.ctrlKey && event.key === 'Backspace' : !event.ctrlKey && !event.metaKey && event.key === 'Delete'
    const copy = (isMac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey) && event.key.toLowerCase() === 'c' && selected.value.size === 1
    if ((remove || copy) && !event.shiftKey) { event.preventDefault(); const photo = props.photos.find(item => selected.value.has(item.path)); if (photo) action(remove ? 'trash' : 'copy', photo); return }
  }
  if (preview.value && !editingPhoto.value && (event.metaKey || event.ctrlKey) && ['+', '=', '-', '_', '0'].includes(event.key)) { event.preventDefault(); changeZoom(event.key === '0' ? 1 : zoom.value * (event.key === '-' || event.key === '_' ? 0.8 : 1.25), pointer.value); return }
  if (editingPhoto.value) { if (event.key === 'Escape') editingPhoto.value = false; return }
  if (preview.value && !menu.value && !event.altKey && !event.ctrlKey && !event.metaKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) { event.preventDefault(); navigatePreview(event.key === 'ArrowLeft' ? -1 : 1); return }
  if (event.key === 'Escape') {
    if (menu.value) { event.preventDefault(); closeMenu(true) }
    else if (info.value) { info.value = null; nextTick(() => document.querySelector('.preview-info')?.focus() || trigger?.focus()) }
    else if (preview.value) { preview.value = null; nextTick(() => trigger?.focus()) }
  }
}
function menuKey(event) {
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
  event.preventDefault()
  const buttons = [...menuElement.value.querySelectorAll('button')]
  const index = buttons.indexOf(document.activeElement)
  const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length
  buttons[next].focus()
}
async function showInfo(photo) {
  info.value = { photo, loading: true }
  try {
    const data = await invoke('photo_info', { path: photo.path })
    if (info.value?.photo.path === photo.path) info.value = { photo, ...data }
  } catch (e) {
    if (info.value?.photo.path === photo.path) info.value = { photo, error: String(e) }
  }
}
async function action(kind, selectedPhoto = null) {
  if (actionBusy) return
  const photo = selectedPhoto || menu.value?.photo
  if (!photo) return
  const paths = [...selected.value]
  const fromViewer = !!menu.value?.fromViewer
  closeMenu()
  actionBusy = true
  try {
    if (kind === 'view') { preview.value = photo; return }
    if (kind === 'reveal') await invoke('reveal_photo', { path: photo.path })
    if (kind === 'info') { await showInfo(photo); return }
    if (kind === 'copy') { await invoke('copy_photo', { path: photo.path }); emit('activity', { message: 'Image copied.', type: 'success' }) }
    if (kind === 'trash') {
      const accepted = await confirm(`Move ${paths.length === 1 ? 'this photo' : `${paths.length} photos`} to the system Trash?`, { title: 'Move to Trash', kind: 'warning', okLabel: 'Move to Trash', cancelLabel: 'Cancel' })
      if (!accepted) return
      const failures = await invoke('trash_photos', { paths })
      if (!failures.length && preview.value?.path === photo.path) { preview.value = null; info.value = null }
      emit('photos-changed')
      selected.value = new Set()
      emit('activity', { message: failures.length ? `Some photos could not be moved: ${failures.join('; ')}` : `${paths.length === 1 ? 'Photo' : `${paths.length} photos`} moved to Trash.`, type: failures.length ? 'error' : 'success' })
    }
  } catch (e) { if (kind === 'info') info.value = null; emit('activity', { message: `Action failed: ${String(e)}`, type: 'error' }) }
  finally { actionBusy = false }
  if (fromViewer && preview.value) document.querySelector('.preview-info')?.focus()
  else trigger?.focus()
}
function dismissOnScroll() { closeMenu() }
onMounted(() => { document.addEventListener('pointerdown', onPointer); document.addEventListener('keydown', onKey); window.addEventListener('scroll', dismissOnScroll, true); window.addEventListener('resize', dismissOnScroll) })
onBeforeUnmount(() => { if (previousBodyOverflow !== null) document.body.style.overflow = previousBodyOverflow; document.removeEventListener('pointerdown', onPointer); document.removeEventListener('keydown', onKey); window.removeEventListener('scroll', dismissOnScroll, true); window.removeEventListener('resize', dismissOnScroll) })
</script>

<template>
    <div ref="gridElement" :class="settings.mode === 'list' ? 'view-list' : 'view-grid'" :style="{ '--columns': settings.columns }">
    <figure v-for="photo in photos" :key="photo.url" :class="['photo', { selected: selected.has(photo.path) }]" tabindex="0" role="button" :aria-pressed="selected.has(photo.path)" :aria-label="readOnly ? photo.name : `${photo.name}, open photo actions with Shift+F10`" @click="selectPhoto($event, photo)" @dblclick="trigger = $event.currentTarget; preview = photo" @keydown.enter.prevent="selectPhoto($event, photo)" @keydown.space.prevent="selectPhoto($event, photo)" @contextmenu="showMenu($event, photo)" @keydown.shift.f10.prevent="showMenu($event, photo)" @keydown.context-menu.prevent="showMenu($event, photo)">
      <img :src="photo.url" :alt="photo.name" loading="lazy">
      <figcaption v-if="settings.mode === 'list'"><strong>{{ photo.name }}</strong><span>{{ photo.modified != null ? new Date(photo.modified * 1000).toLocaleDateString() : 'Date unavailable' }}</span><span>{{ photo.size != null ? `${(photo.size / 1024 / 1024).toFixed(2)} MB` : 'Size unavailable' }}</span><span>{{ photo.name.split('.').pop().toUpperCase() }}</span></figcaption>
    </figure>
    </div>
  <Teleport to="body">
    <div v-if="menu" ref="menuElement" class="photo-menu" role="menu" aria-label="Photo actions" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }" @keydown="menuKey">
      <template v-if="selected.size === 1"><button v-if="!menu.fromViewer" role="menuitem" @click="action('view')">Open</button>
      <button role="menuitem" @click="action('info')">ⓘ &nbsp;View info</button>
      <button role="menuitem" @click="action('copy')">Copy</button>
      <button role="menuitem" @click="action('reveal')">Show in Finder</button></template>
      <button role="menuitem" class="destructive" @click="action('trash')">{{ selected.size === 1 ? 'Move to Trash' : `Move ${selected.size} photos to Trash` }}</button>
    </div>
    <aside v-if="info" class="info-panel" aria-label="Photo information">
      <header class="info-header"><h2>Photo info</h2><button class="info-close" type="button" aria-label="Close information" @click="info = null; nextTick(() => document.querySelector('.preview-info')?.focus() || trigger?.focus())">×</button></header>
      <p v-if="info.loading" class="info-muted">Loading…</p><p v-else-if="info.error" role="alert">Could not load photo information: {{ info.error }}</p>
      <template v-else>
        <div class="info-identity"><h3>{{ info.photo.name }}</h3><p class="info-summary"><span>{{ info.photo.name.includes('.') ? info.photo.name.split('.').pop().toUpperCase() : 'Unknown format' }}</span><span v-if="info.dimensions">{{ info.dimensions[0] }} × {{ info.dimensions[1] }} px</span><span v-if="info.size != null">{{ (info.size / 1024 / 1024).toFixed(2) }} MB</span></p></div>
        <section class="info-section"><h3>Location</h3><p class="info-path" :title="info.photo.path">{{ info.photo.path }}</p></section>
        <section class="info-section"><h3>Details</h3><dl class="info-details"><dt>Created</dt><dd>{{ info.created != null ? new Date(info.created * 1000).toLocaleString() : 'Unavailable' }}</dd><dt>Modified</dt><dd>{{ info.modified != null ? new Date(info.modified * 1000).toLocaleString() : 'Unavailable' }}</dd></dl></section>
        <section v-if="!readOnly" class="info-section"><h3>Tags</h3><div v-if="infoObjects.length || infoScenes.length" class="info-tags"><div v-if="infoObjects.length" class="info-tag-row"><span>Object</span><div><button v-for="tag in infoObjects" :key="tag" type="button" class="info-tag" @click="searchTag(tag, 'object')">{{ tag }}</button></div></div><div v-if="infoScenes.length" class="info-tag-row"><span>Scene</span><div><button v-for="tag in infoScenes" :key="tag" type="button" class="info-tag" @click="searchTag(tag, 'scene')">{{ tag }}</button></div></div></div><p v-else class="info-muted">No searchable tags available.</p></section>
        <section class="info-section"><h3>EXIF</h3><dl v-if="info.exif?.length" class="info-details exif-details"><template v-for="(field, index) in info.exif" :key="index"><dt>{{ field.name }}</dt><dd>{{ field.value }}</dd></template></dl><p v-else class="info-muted">No EXIF metadata available.</p></section>
      </template>
    </aside>
    <div v-if="preview" class="preview-overlay" @contextmenu.prevent="showMenu($event, preview, true)" @click.self="preview = null" role="dialog" aria-modal="true" :aria-label="preview.name">
<svg width="0" height="0" aria-hidden="true" style="position:absolute"><filter id="viewer-tone" color-interpolation-filters="sRGB"><feComponentTransfer><feFuncR type="table" :tableValues="toneCurve(photoEdits[preview.path], 'r')"/><feFuncG type="table" :tableValues="toneCurve(photoEdits[preview.path], 'g')"/><feFuncB type="table" :tableValues="toneCurve(photoEdits[preview.path], 'b')"/></feComponentTransfer></filter></svg>
      <button v-if="!readOnly" class="preview-edit" type="button" @click="editingPhoto = true">Edit</button>
      <button class="preview-info" type="button" aria-label="View photo information" @click="showInfo(preview)">ⓘ</button>
      <button class="preview-close" aria-label="Close photo" @click="preview = null; nextTick(() => trigger?.focus())">×</button>
      <button class="preview-nav previous" type="button" aria-label="Previous photo" :disabled="previewIndex <= 0" @click="navigatePreview(-1)"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 5-7 7 7 7"/></svg></button>
      <div ref="previewCanvas" class="preview-canvas" @wheel.prevent="previewWheel" @pointermove="pointer = { x: $event.clientX, y: $event.clientY }" @pointerdown="startPan" @gesturestart="gestureStart" @gesturechange="gestureChange" @gestureend.prevent><img :src="preview.url" :alt="preview.name" :style="{ ...editStyle(preview), transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom}) ${editStyle(preview).transform || ''}` }" draggable="false"></div><div class="preview-zoom"><button type="button" aria-label="Zoom out" :disabled="zoom <= 1" @click="changeZoom(zoom - 0.25)">−</button><button type="button" aria-label="Reset zoom" @click="changeZoom(1)">{{ Math.round(zoom * 100) }}%</button><button type="button" aria-label="Zoom in" :disabled="zoom >= 5" @click="changeZoom(zoom + 0.25)">+</button></div>
      <button class="preview-nav next" type="button" aria-label="Next photo" :disabled="previewIndex < 0 || previewIndex >= photos.length - 1" @click="navigatePreview(1)"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg></button>
      <div class="preview-name">{{ preview.name }}</div>
    </div>
    <PhotoEditor v-if="editingPhoto && preview" :photo="preview" :initial="photoEdits[preview.path]" @cancel="editingPhoto = false" @save="savePhotoEdits" />
  </Teleport>
</template>

<style scoped>
.exif-details{grid-template-columns:minmax(90px, 40%) minmax(0, 1fr)}.exif-details dt{overflow-wrap:anywhere}

.preview-canvas{position:absolute;inset:60px;display:flex;align-items:center;justify-content:center;overflow:hidden;touch-action:none}.preview-canvas img{user-select:none}.preview-zoom{position:absolute;bottom:48px;display:flex;gap:2px;background:#262b27e8;border:1px solid #ffffff30;border-radius:8px;padding:3px}.preview-zoom button{border:0;border-radius:5px;background:transparent;color:white;padding:5px 10px;cursor:pointer}.preview-zoom button:hover{background:#405447}.preview-zoom button:disabled{opacity:.35;cursor:default}

.preview-edit{position:absolute;right:125px;top:18px;height:40px;padding:0 15px;border:0;border-radius:20px;background:#333;color:#fff;cursor:pointer}

.preview-nav{position:absolute;top:50%;transform:translateY(-50%);display:grid;place-items:center;width:44px;height:44px;border:1px solid #ffffff40;border-radius:50%;background:#202520bb;color:#fff;cursor:pointer}.preview-nav.previous{left:12px}.preview-nav.next{right:12px}.preview-nav svg{width:23px;height:23px}.preview-nav:hover:not(:disabled){background:#405447}.preview-nav:focus-visible{outline:2px solid #9fc7af;outline-offset:3px}.preview-nav:disabled{opacity:.3;cursor:default}

.view-grid{grid-template-columns:repeat(var(--columns),minmax(0,1fr)) !important}.view-list{display:flex;flex-direction:column;gap:4px}.view-list .photo{display:flex;align-items:center;aspect-ratio:auto;height:64px;gap:14px;padding:6px;background:#222622;cursor:pointer}.view-list .photo img{width:52px;height:52px;object-fit:cover;border-radius:3px;flex:none}.view-list figcaption{display:grid;grid-template-columns:minmax(100px,2fr) repeat(3,minmax(65px,1fr));gap:10px;align-items:center;width:100%;font-size:12px;color:#adb6af}.view-list figcaption strong{color:#ecf0ed;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}@media(max-width:700px){.view-grid{grid-template-columns:repeat(min(var(--columns), 3),minmax(0,1fr)) !important}.view-list figcaption{grid-template-columns:minmax(100px,1fr) auto}.view-list figcaption span:nth-of-type(2),.view-list figcaption span:nth-of-type(3){display:none}}
.photo-menu button.destructive{color:#f2a9b3;border-top:1px solid #555;margin-top:5px;border-radius:0;padding-top:12px}.photo-menu button.destructive:hover,.photo-menu button.destructive:focus-visible{background:#58343c}.info-panel{position:fixed;right:0;top:0;bottom:0;z-index:1002;width:min(360px,100vw);padding:28px;background:#222722;border-left:1px solid #465047;box-shadow:-8px 0 30px #0008;overflow:auto;color:#eee}.info-header{display:flex;align-items:center;justify-content:space-between;gap:12px}.info-header h2{margin:0;font-size:17px}.info-close{display:grid;place-items:center;width:32px;height:32px;border:0;border-radius:6px;background:transparent;color:#c6d2c8;font-size:24px;cursor:pointer}.info-close:hover{background:#354037}.info-identity{padding:22px 0 18px}.info-identity h3{margin:0;color:#f0f4f0;font-size:15px;overflow-wrap:anywhere}.info-summary{display:flex;flex-wrap:wrap;gap:5px 0;margin:9px 0 0;color:#aab8ad;font-size:12px}.info-summary span+span::before{content:'·';margin:0 8px;color:#718075}.info-section{padding:17px 0;border-top:1px solid #39433b}.info-section h3{margin:0 0 12px;color:#aab8ad;font-size:11px;font-weight:700;letter-spacing:.08em;text-transform:uppercase}.info-tags{display:grid;gap:12px}.info-tag-row{display:grid;grid-template-columns:55px minmax(0,1fr);gap:8px;align-items:start;font-size:12px;color:#aab8ad}.info-tag-row>span{padding-top:5px}.info-tag-row>div{display:flex;flex-wrap:wrap;gap:6px}.info-tag{border:1px solid #506255;border-radius:5px;background:#29372c;color:#dcebe0;padding:4px 8px;font:inherit;cursor:pointer}.info-tag:hover,.info-tag:focus-visible{background:#3a5240;outline-color:#9fc7af}.info-details{display:grid;grid-template-columns:72px minmax(0,1fr);gap:10px;margin:0;font-size:12px}.info-details dt{color:#aab8ad}.info-details dd{margin:0;color:#e4eae5;overflow-wrap:anywhere}.info-path{margin:0;color:#d6dfd8;font-size:12px;line-height:1.5;overflow-wrap:anywhere}.info-muted{margin:0;color:#aab8ad;font-size:12px}
.photo.selected{outline:3px solid #b6e3c2;outline-offset:-3px}
.view-grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:5px}.photo{aspect-ratio:1;overflow:hidden;margin:0;background:#292d2a;border-radius:3px}.photo:focus-visible{outline:3px solid #9fc7af;outline-offset:-3px}.photo img{display:block;width:100%;height:100%;object-fit:cover}.photo-menu{position:fixed;z-index:1000;min-width:185px;padding:5px;background:#262a27;border:1px solid #525c54;border-radius:9px;box-shadow:0 12px 35px #0009}.photo-menu button{display:block;width:100%;padding:10px 12px;border:0;border-radius:5px;text-align:left;background:transparent;color:#f0f2ef;cursor:pointer;font:inherit;font-size:13px}.photo-menu button:hover,.photo-menu button:focus-visible{background:#405447;outline:none}.preview-overlay{position:fixed;inset:0;z-index:999;background:#000e;display:flex;align-items:center;justify-content:center;padding:60px}.preview-overlay img{max-width:100%;max-height:100%;object-fit:contain}.preview-info{position:absolute;right:74px;top:18px;color:white;background:#333;border:0;border-radius:50%;width:40px;height:40px;font-size:24px;cursor:pointer}.preview-close{position:absolute;right:24px;top:18px;color:white;background:#333;border:0;border-radius:50%;width:40px;height:40px;font-size:26px;cursor:pointer}.preview-name{position:absolute;bottom:18px;color:white}.photo-message{position:fixed;bottom:20px;right:20px;z-index:1001;background:#303a32;color:white;padding:12px 16px;border-radius:8px}.photo-message button{border:0;background:none;color:white;cursor:pointer;font-size:18px}@media(min-width:1500px){.view-grid{grid-template-columns:repeat(4,minmax(0,1fr))}}@media(max-width:600px){.view-grid{grid-template-columns:repeat(2,minmax(0,1fr));gap:4px}}
</style>
