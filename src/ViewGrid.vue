<script setup>
import { ref, nextTick, onMounted, onBeforeUnmount, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { confirm } from '@tauri-apps/plugin-dialog'

const props = defineProps({ photos: { type: Array, default: () => [] }, settings: { type: Object, required: true }, readOnly: { type: Boolean, default: false } })
const emit = defineEmits(['photos-changed'])
const selected = ref(new Set())
let anchor = null
function selectPhoto(event, photo) {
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
const message = ref('')
const info = ref(null)
let trigger = null

async function showMenu(event, photo) {
  event.preventDefault()
  if (props.readOnly) return
  trigger = event.currentTarget
  if (!selected.value.has(photo.path)) { selected.value = new Set([photo.path]); anchor = photo.path }
  message.value = ''
  const keyboard = event.type === 'keydown'
  const bounds = trigger.getBoundingClientRect()
  menu.value = { photo, x: keyboard ? bounds.left : event.clientX, y: keyboard ? bounds.bottom : event.clientY }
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
async function action(kind) {
  const photo = menu.value.photo
  const paths = [...selected.value]
  closeMenu()
  try {
    if (kind === 'view') { preview.value = photo; return }
    if (kind === 'reveal') await invoke('reveal_photo', { path: photo.path })
    if (kind === 'info') { await showInfo(photo); return }
    if (kind === 'copy') { await invoke('copy_photo', { path: photo.path }); message.value = 'Image copied.' }
    if (kind === 'trash') {
      const accepted = await confirm(`Move ${paths.length === 1 ? 'this photo' : `${paths.length} photos`} to the system Trash?`, { title: 'Move to Trash', kind: 'warning', okLabel: 'Move to Trash', cancelLabel: 'Cancel' })
      if (!accepted) return
      const failures = await invoke('trash_photos', { paths })
      emit('photos-changed')
      selected.value = new Set()
      message.value = failures.length ? `Some photos could not be moved: ${failures.join('; ')}` : `${paths.length === 1 ? 'Photo' : `${paths.length} photos`} moved to Trash.`
    }
  } catch (e) { if (kind === 'info') info.value = null; message.value = `Action failed: ${String(e)}` }
  trigger?.focus()
}
function dismissOnScroll() { closeMenu() }
onMounted(() => { document.addEventListener('pointerdown', onPointer); document.addEventListener('keydown', onKey); window.addEventListener('scroll', dismissOnScroll, true); window.addEventListener('resize', dismissOnScroll) })
onBeforeUnmount(() => { document.removeEventListener('pointerdown', onPointer); document.removeEventListener('keydown', onKey); window.removeEventListener('scroll', dismissOnScroll, true); window.removeEventListener('resize', dismissOnScroll) })
</script>

<template>
    <div :class="settings.mode === 'list' ? 'view-list' : 'view-grid'" :style="{ '--columns': settings.columns }">
    <figure v-for="photo in photos" :key="photo.url" :class="['photo', { selected: selected.has(photo.path) }]" tabindex="0" role="button" :aria-pressed="selected.has(photo.path)" :aria-label="readOnly ? photo.name : `${photo.name}, open photo actions with Shift+F10`" @click="selectPhoto($event, photo)" @dblclick="trigger = $event.currentTarget; preview = photo" @keydown.enter.prevent="selectPhoto($event, photo)" @keydown.space.prevent="selectPhoto($event, photo)" @contextmenu="showMenu($event, photo)" @keydown.shift.f10.prevent="showMenu($event, photo)" @keydown.context-menu.prevent="showMenu($event, photo)">
      <img :src="photo.url" :alt="photo.name" loading="lazy">
      <figcaption v-if="settings.mode === 'list'"><strong>{{ photo.name }}</strong><span>{{ photo.modified != null ? new Date(photo.modified * 1000).toLocaleDateString() : 'Date unavailable' }}</span><span>{{ photo.size != null ? `${(photo.size / 1024 / 1024).toFixed(2)} MB` : 'Size unavailable' }}</span><span>{{ photo.name.split('.').pop().toUpperCase() }}</span></figcaption>
    </figure>
    </div>
  <Teleport to="body">
    <div v-if="menu" ref="menuElement" class="photo-menu" role="menu" aria-label="Photo actions" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }" @keydown="menuKey">
      <template v-if="selected.size === 1"><button role="menuitem" @click="action('view')">Open</button>
      <button role="menuitem" @click="action('info')">ⓘ &nbsp;View info</button>
      <button role="menuitem" @click="action('copy')">Copy</button>
      <button role="menuitem" @click="action('reveal')">Show in Finder</button></template>
      <button role="menuitem" class="destructive" @click="action('trash')">{{ selected.size === 1 ? 'Move to Trash' : `Move ${selected.size} photos to Trash` }}</button>
    </div>
    <aside v-if="info" class="info-panel" aria-label="Photo information"><button class="info-close" aria-label="Close information" @click="info = null; nextTick(() => document.querySelector('.preview-info')?.focus() || trigger?.focus())">×</button><h2>Photo info</h2><p v-if="info.loading">Loading…</p><p v-else-if="info.error" role="alert">Could not load photo information: {{ info.error }}</p><dl v-else><dt>Name</dt><dd>{{ info.photo.name }}</dd><dt>Format</dt><dd>{{ info.photo.name.split('.').pop().toUpperCase() }}</dd><dt>Dimensions</dt><dd>{{ info.dimensions ? `${info.dimensions[0]} × ${info.dimensions[1]} px` : 'Unavailable' }}</dd><dt>Size</dt><dd>{{ (info.size / 1024 / 1024).toFixed(2) }} MB</dd><dt>Created</dt><dd>{{ info.created ? new Date(info.created * 1000).toLocaleString() : 'Unavailable' }}</dd><dt>Modified</dt><dd>{{ info.modified ? new Date(info.modified * 1000).toLocaleString() : 'Unavailable' }}</dd><dt>Location</dt><dd>{{ info.photo.path }}</dd></dl></aside>
    <div v-if="preview" class="preview-overlay" @click.self="preview = null" role="dialog" aria-modal="true" :aria-label="preview.name">
      <button class="preview-info" type="button" aria-label="View photo information" @click="showInfo(preview)">ⓘ</button>
      <button class="preview-close" aria-label="Close photo" @click="preview = null; nextTick(() => trigger?.focus())">×</button>
      <img :src="preview.url" :alt="preview.name">
      <div class="preview-name">{{ preview.name }}</div>
    </div>
    <p v-if="message" class="photo-message" role="status">{{ message }} <button aria-label="Dismiss" @click="message = ''">×</button></p>
  </Teleport>
</template>

<style scoped>
.view-grid{grid-template-columns:repeat(var(--columns),minmax(0,1fr)) !important}.view-list{display:flex;flex-direction:column;gap:4px}.view-list .photo{display:flex;align-items:center;aspect-ratio:auto;height:64px;gap:14px;padding:6px;background:#222622;cursor:pointer}.view-list .photo img{width:52px;height:52px;object-fit:cover;border-radius:3px;flex:none}.view-list figcaption{display:grid;grid-template-columns:minmax(100px,2fr) repeat(3,minmax(65px,1fr));gap:10px;align-items:center;width:100%;font-size:12px;color:#adb6af}.view-list figcaption strong{color:#ecf0ed;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}@media(max-width:700px){.view-grid{grid-template-columns:repeat(min(var(--columns), 3),minmax(0,1fr)) !important}.view-list figcaption{grid-template-columns:minmax(100px,1fr) auto}.view-list figcaption span:nth-of-type(2),.view-list figcaption span:nth-of-type(3){display:none}}
.photo-menu button.destructive{color:#f2a9b3;border-top:1px solid #555;margin-top:5px;border-radius:0;padding-top:12px}.photo-menu button.destructive:hover,.photo-menu button.destructive:focus-visible{background:#58343c}.info-panel{position:fixed;right:0;top:0;bottom:0;z-index:1002;width:min(360px,100vw);padding:28px;background:#222722;border-left:1px solid #465047;box-shadow:-8px 0 30px #0008;overflow:auto;color:#eee}.info-panel h2{margin:0 0 28px}.info-panel dt{color:#9ba99e;font-size:12px;margin-top:18px}.info-panel dd{margin:5px 0;overflow-wrap:anywhere;font-size:14px}.info-close{float:right;background:none;border:0;color:#eee;font-size:28px;cursor:pointer}
.photo.selected{outline:3px solid #b6e3c2;outline-offset:-3px}
.view-grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:5px}.photo{aspect-ratio:1;overflow:hidden;margin:0;background:#292d2a;border-radius:3px}.photo:focus-visible{outline:3px solid #9fc7af;outline-offset:-3px}.photo img{display:block;width:100%;height:100%;object-fit:cover}.photo-menu{position:fixed;z-index:1000;min-width:185px;padding:5px;background:#262a27;border:1px solid #525c54;border-radius:9px;box-shadow:0 12px 35px #0009}.photo-menu button{display:block;width:100%;padding:10px 12px;border:0;border-radius:5px;text-align:left;background:transparent;color:#f0f2ef;cursor:pointer;font:inherit;font-size:13px}.photo-menu button:hover,.photo-menu button:focus-visible{background:#405447;outline:none}.preview-overlay{position:fixed;inset:0;z-index:999;background:#000e;display:flex;align-items:center;justify-content:center;padding:60px}.preview-overlay img{max-width:100%;max-height:100%;object-fit:contain}.preview-info{position:absolute;right:74px;top:18px;color:white;background:#333;border:0;border-radius:50%;width:40px;height:40px;font-size:24px;cursor:pointer}.preview-close{position:absolute;right:24px;top:18px;color:white;background:#333;border:0;border-radius:50%;width:40px;height:40px;font-size:26px;cursor:pointer}.preview-name{position:absolute;bottom:18px;color:white}.photo-message{position:fixed;bottom:20px;right:20px;z-index:1001;background:#303a32;color:white;padding:12px 16px;border-radius:8px}.photo-message button{border:0;background:none;color:white;cursor:pointer;font-size:18px}@media(min-width:1500px){.view-grid{grid-template-columns:repeat(4,minmax(0,1fr))}}@media(max-width:600px){.view-grid{grid-template-columns:repeat(2,minmax(0,1fr));gap:4px}}
</style>
